// NEBULA × Luật Mỹ — shared data path for the law demo page and its Node
// verification harness. Environment-agnostic: callers inject a rulite
// Engine (web pkg in the browser, pkg-node in the harness), the term
// vocabulary, and a docText(docId) accessor over the corpus.
// Original code, MIT.
//
// Phrase search = rulite-native inverted index, as in the spike:
// posting lists are fetched with engine range_values over the `postings`
// PK index, intersected, then verified as exact substrings on candidate
// docs (no positional index — stated plainly on the page).
// Two cheap wins over the spike path are applied here:
//   1. postings ship/store as u32 pairs (postings_u32.bin) instead of
//      f64 pairs — the stored index halves (67.9 MB vs 135.7 MB raw);
//      values convert to f64 only when handed to the engine, whose
//      column types are f64/u16 (term ids reach 74,796 > u16 max).
//   2. posting lists are intersected smallest-first with a two-pointer
//      merge (the spike intersected in phrase order through JS Sets).

export const TOKEN_RE = /[a-z0-9]+(?:'[a-z]+)?/g;

export function tokenize(text) {
  return text.toLowerCase().match(TOKEN_RE) || [];
}

// ---- binary payload parsers (the .bin files are little-endian) ----

// Layout: u64 row count, then `ncols` f64 columns back to back.
export function parseF64Cols(buf, ncols) {
  const n = Number(new DataView(buf).getBigUint64(0, true));
  const cols = [];
  for (let c = 0; c < ncols; c++) {
    cols.push(new Float64Array(buf, 8 + c * n * 8, n));
  }
  return { n, cols };
}

// Layout: u64 pair count, then n u32 term ids, then n u32 doc ids,
// sorted by (term, doc) — the same order the spike's f64 file used.
export function parseU32Postings(buf) {
  const n = Number(new DataView(buf).getBigUint64(0, true));
  const term = new Uint32Array(buf, 8, n);
  const doc = new Uint32Array(buf, 8 + n * 4, n);
  return { n, term, doc };
}

// PDV1 layout (postings_dv.bin): u64 pair count, then a delta-varint
// (unsigned LEB128) stream. For each pair i in (term, doc) order:
//   varint(term[i] - (i ? term[i-1] : 0))
//   varint(term changed or i==0 ? doc[i] : doc[i] - doc[i-1])
// Decodes to exactly the same {n, term, doc} as parseU32Postings.
export function parsePostingsDV(buf) {
  const n = Number(new DataView(buf).getBigUint64(0, true));
  const bytes = new Uint8Array(buf);
  const term = new Uint32Array(n);
  const doc = new Uint32Array(n);
  let pos = 8;
  function readVarint() {
    let result = 0, shift = 0;
    for (;;) {
      const b = bytes[pos++];
      result |= (b & 0x7f) << shift;
      if (!(b & 0x80)) break;
      shift += 7;
    }
    return result >>> 0;
  }
  let prevTerm = 0, prevDoc = 0;
  for (let i = 0; i < n; i++) {
    const dt = readVarint();
    const t = (prevTerm + dt) >>> 0;
    const dd = readVarint();
    const d = (i === 0 || dt !== 0) ? dd : (prevDoc + dd) >>> 0;
    term[i] = t; doc[i] = d;
    prevTerm = t; prevDoc = d;
  }
  return { n, term, doc };
}

// ---- table loading ----
// sectionsCols/edgesCols/edgesInCols: parseF64Cols results.
// postings: parseU32Postings result. Returns per-table load ms.
export function loadLawTables(engine, { sectionsCols, edgesCols, edgesInCols, postings }) {
  const times = {};
  let t0 = performance.now();
  engine.create_table("sections");
  for (const c of sectionsCols.cols) engine.add_column("sections", c);
  engine.build_pk_index("sections", 0);
  times.sections = performance.now() - t0;

  t0 = performance.now();
  engine.create_table("citations");
  engine.add_column("citations", edgesCols.cols[0]);
  engine.add_column("citations", edgesCols.cols[1]);
  engine.build_pk_index("citations", 0);
  times.citations = performance.now() - t0;

  t0 = performance.now();
  engine.create_table("citations_in");
  engine.add_column("citations_in", edgesInCols.cols[0]);
  engine.add_column("citations_in", edgesInCols.cols[1]);
  engine.build_pk_index("citations_in", 0);
  times.citations_in = performance.now() - t0;

  if (postings) times.postings = loadPostings(engine, postings);
  return times;
}

// Load only the postings table (u32 pairs -> f64 engine columns).
// Returns load ms. Used standalone by the page's stage-2 lazy load.
export function loadPostings(engine, postings) {
  const t0 = performance.now();
  const termF = Float64Array.from(postings.term);
  const docF = Float64Array.from(postings.doc);
  engine.create_table("postings");
  engine.add_column("postings", termF);
  engine.add_column("postings", docF);
  engine.build_pk_index("postings", 0);
  return performance.now() - t0;
}

// Two-pointer merge intersection of two ascending numeric arrays.
export function intersect2(a, b) {
  const out = [];
  let i = 0, j = 0;
  while (i < a.length && j < b.length) {
    if (a[i] === b[j]) { out.push(a[i]); i++; j++; }
    else if (a[i] < b[j]) i++;
    else j++;
  }
  return out;
}

export function makeLawSearch(engine, vocab, docText) {
  // vocab: Map term -> term id
  function postingList(term) {
    const id = vocab.get(term);
    if (id === undefined) return null;
    return engine.range_values("postings", id, id + 1, 1);
  }

  // Phrase search with the spike's semantics: a doc is a hit iff its
  // text contains the phrase as an exact substring (case-insensitive).
  // Single-term queries skip verification — posting-list membership is
  // already exact for a single term.
  function phraseSearch(phrase) {
    const terms = tokenize(phrase);
    const parts = { fetch: 0, intersect: 0, verify: 0 };
    if (terms.length === 0) return { terms, hits: [], candidates: 0, parts };
    let t0 = performance.now();
    const lists = terms.map(postingList);
    parts.fetch = performance.now() - t0;
    if (lists.some((l) => l === null || l.length === 0)) {
      return { terms, hits: [], candidates: 0, parts };
    }
    if (terms.length === 1) {
      return { terms, hits: Array.from(lists[0]), candidates: lists[0].length, parts };
    }
    t0 = performance.now();
    const bySize = [...lists].sort((a, b) => a.length - b.length); // smallest-first
    let cand = bySize[0];
    for (let i = 1; i < bySize.length; i++) cand = intersect2(cand, bySize[i]);
    parts.intersect = performance.now() - t0;
    t0 = performance.now();
    const needle = phrase.toLowerCase();
    const hits = [];
    for (const d of cand) {
      if (docText(d).toLowerCase().includes(needle)) hits.push(d);
    }
    parts.verify = performance.now() - t0;
    return { terms, hits, candidates: cand.length, parts };
  }

  return {
    phraseSearch,
    postingList,
    outCitations: (doc) => engine.range_values("citations", doc, doc + 1, 1),
    inCitations: (doc) => engine.range_values("citations_in", doc, doc + 1, 1),
    pointWords: (doc) => engine.point("sections", doc, 5),
    sectionsPerTitle: () => engine.group_by("sections", 1, 0),
    mostCited: () => engine.group_by("citations_in", 0, 1),
  };
}
