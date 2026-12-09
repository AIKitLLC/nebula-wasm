// Tag extraction + full-text search index — pure JS, no DOM.
//
// Tag layers produced for a recording:
//   context  : url / title / domain / timestamp (captured live by extension)
//   activity : chapter labels from chapters.js (idle/steady/burst + ranges)
//   content  : tokens + error hits extracted from OCR text (ocr.js); this
//              module only *processes* text it is given — it never invents
//              OCR output. When OCR has not run, content tags are empty.

export const ERROR_KEYWORDS = [
  "error", "exception", "failed", "failure", "fatal", "panic", "traceback",
  "undefined", "not found", "404", "500", "timeout", "timed out", "denied",
  "invalid", "warning", "crash", "rejected", "unauthorized", "forbidden",
];

const STOPWORDS = new Set([
  "the", "and", "for", "with", "this", "that", "from", "are", "was", "were",
  "you", "your", "have", "has", "not", "but", "all", "can", "our", "their",
  "them", "then", "than", "into", "over", "under", "per", "via",
]);

export function tokenize(text) {
  if (!text) return [];
  return (text.toLowerCase().match(/[a-z0-9][a-z0-9_.$/-]*/g) || [])
    .filter((t) => t.length >= 2 && !/^\d+$/.test(t));
}

// Extract content tags from one block of OCR text (one chapter's worth).
// Returns { tokens: [top tokens], errors: [{keyword, count, snippet}] }
export function extractContentTags(text, { maxTokens = 24 } = {}) {
  const freq = new Map();
  for (const t of tokenize(text)) {
    if (STOPWORDS.has(t)) continue;
    freq.set(t, (freq.get(t) || 0) + 1);
  }
  const tokens = [...freq.entries()]
    .sort((a, b) => b[1] - a[1])
    .slice(0, maxTokens)
    .map(([t]) => t);
  const errors = [];
  const lower = (text || "").toLowerCase();
  const lines = (text || "").split(/\r?\n/);
  for (const kw of ERROR_KEYWORDS) {
    let count = 0, idx = 0;
    while ((idx = lower.indexOf(kw, idx)) !== -1) { count++; idx += kw.length; }
    if (count) {
      const line = lines.find((l) => l.toLowerCase().includes(kw)) || "";
      errors.push({ keyword: kw, count, snippet: line.trim().slice(0, 140) });
    }
  }
  return { tokens, errors };
}

// Build a search index over recordings.
// Recording shape: { id, title, context:{url,domain}, createdAt,
//   chapters:[{startSec,label}], tags:{content:[], errors:[{keyword}]},
//   ocrByChapter: [{startSec, text}] (may be empty) }
export function buildIndex(recordings) {
  const index = new Map();
  const add = (token, hit) => {
    if (!token) return;
    const key = token.toLowerCase();
    if (!index.has(key)) index.set(key, []);
    index.get(key).push(hit);
  };
  for (const rec of recordings) {
    const base = { recId: rec.id, title: rec.title || rec.context?.title || "" };
    for (const t of tokenize(rec.context?.url || "")) add(t, { ...base, sec: 0, kind: "context" });
    for (const t of tokenize(rec.context?.domain || "")) add(t, { ...base, sec: 0, kind: "context" });
    for (const t of tokenize(base.title)) add(t, { ...base, sec: 0, kind: "context" });
    for (const ch of rec.chapters || []) {
      add(ch.label, { ...base, sec: ch.startSec, kind: "activity" });
    }
    for (const t of rec.tags?.content || []) add(t, { ...base, sec: 0, kind: "content" });
    for (const e of rec.tags?.errors || []) add(e.keyword, { ...base, sec: e.sec ?? 0, kind: "error" });
    for (const seg of rec.ocrByChapter || []) {
      for (const t of new Set(tokenize(seg.text))) {
        add(t, { ...base, sec: seg.startSec, kind: "ocr" });
      }
    }
  }
  return index;
}

// Multi-token AND search; returns hits sorted by (recording, second).
export function searchIndex(index, query) {
  const tokens = tokenize(query);
  if (!tokens.length) return [];
  let hits = null;
  for (const t of tokens) {
    const cur = index.get(t) || [];
    if (hits === null) { hits = cur.slice(); continue; }
    const keys = new Set(cur.map((h) => h.recId + "@" + h.sec));
    hits = hits.filter((h) => keys.has(h.recId + "@" + h.sec));
  }
  return (hits || []).sort((a, b) =>
    a.recId === b.recId ? a.sec - b.sec : String(a.recId).localeCompare(String(b.recId)));
}
