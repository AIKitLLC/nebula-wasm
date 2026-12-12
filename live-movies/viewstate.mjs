// viewstate.mjs — shareable deep-link state for Movies LIVE.
// Encodes the full current view (genre + 5 filter dimensions) into the
// URL query string and parses it back with strict validation against
// the exact option sets the page offers. Defaults encode to "" so the
// plain URL stays clean; unknown/invalid values fall back to defaults
// (a hand-edited or stale link can never put the page in a state its
// own controls could not produce).
export const ERA_VALUES = ["0,9999", "0,1949", "1950,1959", "1960,1969", "1970,1979",
  "1980,1989", "1990,1999", "2000,2009", "2010,2019", "2020,9999"];
export const RUNTIME_VALUES = ["0,9999", "0,90", "91,120", "121,150", "151,9999"];
export const VOTES_VALUES = [0, 10000, 50000, 100000, 250000, 500000, 1000000];
export const GENRE_COUNT = 23;

export const DEFAULT_VIEW = Object.freeze({
  genre: -1, minRating: 0, era: "0,9999", minVotes: 0, runtime: "0,9999", titleQuery: "",
});

export function parseViewState(search) {
  const p = new URLSearchParams(typeof search === "string" ? search : "");
  const st = { ...DEFAULT_VIEW };
  const g = Number(p.get("g"));
  if (p.has("g") && Number.isInteger(g) && g >= -1 && g < GENRE_COUNT) st.genre = g;
  const r = Number(p.get("r"));
  if (p.has("r") && Number.isFinite(r)) st.minRating = Math.min(9, Math.max(0, Math.round(r * 2) / 2));
  if (ERA_VALUES.includes(p.get("e"))) st.era = p.get("e");
  const v = Number(p.get("v"));
  if (p.has("v") && VOTES_VALUES.includes(v)) st.minVotes = v;
  if (RUNTIME_VALUES.includes(p.get("rt"))) st.runtime = p.get("rt");
  if (p.has("q")) st.titleQuery = p.get("q").trim().toLowerCase().slice(0, 60);
  return st;
}

export function encodeViewState(st) {
  const p = new URLSearchParams();
  if (st.genre !== -1) p.set("g", String(st.genre));
  if (st.minRating > 0) p.set("r", String(st.minRating));
  if (st.era !== "0,9999") p.set("e", st.era);
  if (st.minVotes > 0) p.set("v", String(st.minVotes));
  if (st.runtime !== "0,9999") p.set("rt", st.runtime);
  if (st.titleQuery) p.set("q", st.titleQuery);
  const s = p.toString();
  return s ? "?" + s : "";
}

// Split an "lo,hi" option value into the numeric range the page state uses.
export function rangeOf(value) {
  const [lo, hi] = String(value).split(",").map(Number);
  return [lo, hi];
}
