// layout.mjs — deterministic galaxy layout for NEBULA x Movies LIVE.
//
// The page queries the rulite engine (group_by aggregates + column
// slices) and hands the results here; this module only does geometry.
// It mirrors ../movies/build_movies.mjs exactly — same seeded RNG, same
// stream order (4 draws per movie, in row order), same cluster packing,
// same size/colour formulas — so the "all genres" view reproduces the
// shipped points.bin positions (pre-shuffle) bit-for-bit, and a genre
// view is the SAME points re-centred and zoomed: the morph between
// views is then a pure geometric flight, not a re-roll.

export function makeRng(seed) {
  let s = BigInt(seed);
  return () => {
    s = (s * 6364136223846793005n + 1442695040888963407n) & 0xffffffffffffffffn;
    return Number((s >> 33n) & 0xffffffffn) / 4294967295;
  };
}

// NEBULA colour ramp: t=0 white-blue -> t=0.5 violet -> t=1 magenta.
export function ramp(t) {
  if (t < 0.5) { const k = t * 2; return [0.92 - 0.25 * k, 0.95 - 0.45 * k, 1.0]; }
  const k = (t - 0.5) * 2; return [0.67 + 0.33 * k, 0.50 - 0.28 * k, 1.0 - 0.25 * k];
}

// aggRows: [{id, name, count, meanRating, sumVotes}] from engine group_by.
// Returns genres ranked by count desc with cluster centre/radius/colour.
export function buildLayout(aggRows, totalRows) {
  const ranked = [...aggRows].sort((a, b) => b.count - a.count);
  const G = ranked.length, golden = 2.3999631;
  const rMin = Math.min(...aggRows.map((g) => g.meanRating));
  const rMax = Math.max(...aggRows.map((g) => g.meanRating));
  // colour per genre uses the MOVIE-level rating range in build_movies
  // (colourOf over individual ratings); the layout only needs each
  // genre's own colour for the legend — computed by the caller.
  ranked.forEach((g, rank) => {
    const cr = 8.8 * Math.sqrt((rank + 0.5) / G);
    const a = rank * golden;
    g.center = [cr * Math.cos(a), cr * Math.sin(a)];
    g.radius = 0.55 + 2.3 * Math.sqrt(g.count / totalRows);
    g.rank = rank;
  });
  return ranked;
}

// Build the GalaxyPoint buffer (8 x f32: xyz, size, rgba) for one view.
//   genreCol/votesCol/ratingCol: full column slices from the engine.
//   ranked: buildLayout output. genreFilter: -1 = all genres (global
//   layout); otherwise only that genre's movies, re-centred to the
//   origin and scaled so the cluster fills the view.
//   minRating (default 0 = off): keep only movies with rating >=
//   minRating. The filter is applied AFTER the RNG draws, exactly like
//   the genre filter, so a surviving movie keeps the identical
//   position/size/colour it has in the unfiltered view — the morph
//   between rating views is the same pure geometric flight.
//   yearCol + minYear/maxYear (defaults null / 0 / 9999 = off): keep
//   only movies with minYear <= year <= maxYear. Same post-RNG-draw
//   rule, so it composes with the genre and rating filters and keeps
//   survivor positions identical. Movies with unknown year (0) fall
//   outside every real era range (minYear >= 1), which is the honest
//   semantics: an undated movie belongs to no decade.
//   minVotes (default 0 = off): keep only movies with votes >=
//   minVotes. Same post-RNG-draw rule; the votes column is already in
//   the table (it drives point size), so this filter needs no data
//   change. It composes with genre + rating + era.
//   runtimeCol + minRuntime/maxRuntime (defaults null / 0 / 9999 =
//   off): keep only movies with minRuntime <= runtime <= maxRuntime
//   (runtimeMinutes; 0 = unknown, which falls in the lowest bucket
//   only, exactly like unknown year falls in the pre-1950 era).
//   Same post-RNG-draw rule; composes with all filters above.
// Top-N by votes among the survivors of the SAME filter predicate
// buildPoints applies (genre focus + rating + era + votes + runtime).
// movies_rows.bin rows are stored in numVotes-desc order (build_rows.mjs
// sort), so the first `limit` survivors in row order ARE the top-N by
// votes of the current view — no sort needed. The harness verifies this
// against an independent sort-based reference. Returns
// [{row, title, year, rating, votes}] (title from the titles sidecar,
// aligned by row index; may be null entries if the sidecar is absent).
// Title search predicate: case-insensitive substring on the
// row-aligned titles sidecar. Empty query = off. A non-empty query
// with no sidecar loaded matches NOTHING (honest: the page cannot
// search titles it has not loaded; the page re-triggers the build
// once the sidecar lands).
export function titleMatches(title, titleQuery) {
  if (!titleQuery) return true;
  if (title == null) return false;
  return title.toLowerCase().includes(titleQuery);
}

export function topByVotes({ titles, genreCol, votesCol, ratingCol, yearCol = null, runtimeCol = null, genreFilter = -1, minRating = 0, minYear = 0, maxYear = 9999, minVotes = 0, minRuntime = 0, maxRuntime = 9999, titleQuery = "", limit = 10 }) {
  const q = (titleQuery || "").trim().toLowerCase();
  const out = [];
  const n = genreCol.length;
  for (let i = 0; i < n && out.length < limit; i++) {
    if (genreFilter >= 0 && genreCol[i] !== genreFilter) continue;
    if (ratingCol[i] < minRating) continue;
    if (yearCol && (yearCol[i] < minYear || yearCol[i] > maxYear)) continue;
    if (votesCol[i] < minVotes) continue;
    if (runtimeCol && (runtimeCol[i] < minRuntime || runtimeCol[i] > maxRuntime)) continue;
    if (!titleMatches(titles ? titles[i] : null, q)) continue;
    out.push({ row: i, title: titles ? titles[i] : null, year: yearCol ? yearCol[i] : 0, rating: ratingCol[i], votes: votesCol[i] });
  }
  return out;
}

// The RNG stream always runs over ALL movies in row order, so a movie
// keeps the same in-cluster position in both views.
export function buildPoints({ genreCol, votesCol, ratingCol, ranked, genreFilter, minRating = 0, yearCol = null, minYear = 0, maxYear = 9999, minVotes = 0, runtimeCol = null, minRuntime = 0, maxRuntime = 9999, titles = null, titleQuery = "" }) {
  const titleQ = (titleQuery || "").trim().toLowerCase();
  const n = genreCol.length;
  let lvMin = Infinity, lvMax = -Infinity, rMin = Infinity, rMax = -Infinity;
  const lv = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    lv[i] = Math.log10(votesCol[i]);
    if (lv[i] < lvMin) lvMin = lv[i];
    if (lv[i] > lvMax) lvMax = lv[i];
    if (ratingCol[i] < rMin) rMin = ratingCol[i];
    if (ratingCol[i] > rMax) rMax = ratingCol[i];
  }
  const colourOf = (rating) => ramp(1 - (rating - rMin) / (rMax - rMin || 1));
  const byId = new Map(ranked.map((g) => [g.id, g]));
  const focus = genreFilter >= 0 ? byId.get(genreFilter) : null;
  const zoom = focus ? 6.2 / focus.radius : 1;

  // With a rating or era filter the survivor count is not known up
  // front, so allocate for the worst case and return a subarray;
  // without one the exact cap check below keeps the historical
  // behaviour byte-for-byte.
  const filtered = minRating > 0 || minYear > 0 || maxYear < 9999 || minVotes > 0 || minRuntime > 0 || maxRuntime < 9999 || titleQ !== "";
  const cap = filtered ? n : (focus ? focus.count : n);
  const buf = new Float32Array(cap * 8);
  const rnd = makeRng(0x5eedn);
  let w = 0;
  for (let i = 0; i < n; i++) {
    const g = byId.get(genreCol[i]);
    const th = rnd() * Math.PI * 2, rr = g.radius * Math.sqrt(rnd());
    let x = g.center[0] + rr * Math.cos(th);
    let y = (rnd() + rnd() - 1.0) * (0.18 + g.radius * 0.1);
    let z = g.center[1] + rr * Math.sin(th);
    if (focus) {
      if (genreCol[i] !== genreFilter) continue;
      x = (x - focus.center[0]) * zoom;
      z = (z - focus.center[1]) * zoom;
      y = y * 1.6;
    }
    if (ratingCol[i] < minRating) continue;
    if (yearCol && (yearCol[i] < minYear || yearCol[i] > maxYear)) continue;
    if (votesCol[i] < minVotes) continue;
    if (runtimeCol && (runtimeCol[i] < minRuntime || runtimeCol[i] > maxRuntime)) continue;
    if (!titleMatches(titles ? titles[i] : null, titleQ)) continue;
    const o = w * 8; w++;
    buf[o] = x; buf[o + 1] = y; buf[o + 2] = z;
    buf[o + 3] = 0.04 + 0.12 * ((lv[i] - lvMin) / (lvMax - lvMin || 1));
    const [r, gg, b] = colourOf(ratingCol[i]);
    buf[o + 4] = r; buf[o + 5] = gg; buf[o + 6] = b; buf[o + 7] = 0.45;
  }
  if (filtered) return buf.subarray(0, w * 8);
  if (w !== cap) throw new Error(`buildPoints wrote ${w}, expected ${cap}`);
  return buf;
}
