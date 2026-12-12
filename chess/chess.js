// Minimal legal chess move generator + SAN matcher, written for the Lichess
// compression spike. Original code, MIT. Board: Int8Array(64), sq = file + 8*rank,
// rank 0 = rank 1. Pieces: P=1 N=2 B=3 R=4 Q=5 K=6, white +, black -.
// The move ORDER produced by legalMoves() is the encoding contract: encoder and
// decoder both call this same generator, so the order is canonical by construction.
export const P = 1, N = 2, B = 3, R = 4, Q = 5, K = 6;
const KN = [[1,2],[2,1],[2,-1],[1,-2],[-1,-2],[-2,-1],[-2,1],[-1,2]];
const KDIR = [[1,0],[1,1],[0,1],[-1,1],[-1,0],[-1,-1],[0,-1],[1,-1]];
const BDIR = [[1,1],[1,-1],[-1,1],[-1,-1]];
const RDIR = [[1,0],[-1,0],[0,1],[0,-1]];

export function startState() {
  const b = new Int8Array(64);
  const back = [R, N, B, Q, K, B, N, R];
  for (let f = 0; f < 8; f++) {
    b[f] = back[f]; b[8 + f] = P; b[48 + f] = -P; b[56 + f] = -back[f];
  }
  return { b, turn: 1, cast: 15, ep: -1 }; // cast bits: 1 WK, 2 WQ, 4 BK, 8 BQ
}

export function fenState(fen) {
  const st = startState(); st.b.fill(0); st.cast = 0; st.ep = -1;
  const [place, turn, cast, ep] = fen.split(/\s+/);
  const mp = { p: P, n: N, b: B, r: R, q: Q, k: K };
  let r = 7, f = 0;
  for (const ch of place) {
    if (ch === "/") { r--; f = 0; }
    else if (/\d/.test(ch)) f += +ch;
    else { st.b[f + 8 * r] = (ch === ch.toUpperCase() ? 1 : -1) * mp[ch.toLowerCase()]; f++; }
  }
  st.turn = turn === "w" ? 1 : -1;
  if (cast.includes("K")) st.cast |= 1; if (cast.includes("Q")) st.cast |= 2;
  if (cast.includes("k")) st.cast |= 4; if (cast.includes("q")) st.cast |= 8;
  if (ep && ep !== "-") st.ep = (ep.charCodeAt(0) - 97) + 8 * (ep.charCodeAt(1) - 49);
  return st;
}

export function isAttacked(b, sq, by) { // by: +1 white, -1 black
  const f = sq & 7, r = sq >> 3;
  // pawns: a white pawn attacks from one rank below sq
  const pr = r - by;
  if (pr >= 0 && pr < 8) for (const df of [-1, 1]) {
    const pf = f + df; if (pf >= 0 && pf < 8 && b[pf + 8 * pr] === by * P) return true;
  }
  for (const [df, dr] of KN) {
    const nf = f + df, nr = r + dr;
    if (nf >= 0 && nf < 8 && nr >= 0 && nr < 8 && b[nf + 8 * nr] === by * N) return true;
  }
  for (const [df, dr] of KDIR) {
    const nf = f + df, nr = r + dr;
    if (nf >= 0 && nf < 8 && nr >= 0 && nr < 8 && b[nf + 8 * nr] === by * K) return true;
  }
  for (const [dirs, kinds] of [[BDIR, [B, Q]], [RDIR, [R, Q]]]) for (const [df, dr] of dirs) {
    let nf = f + df, nr = r + dr;
    while (nf >= 0 && nf < 8 && nr >= 0 && nr < 8) {
      const pc = b[nf + 8 * nr];
      if (pc !== 0) { if (pc === by * kinds[0] || pc === by * kinds[1]) return true; break; }
      nf += df; nr += dr;
    }
  }
  return false;
}

function pseudoMoves(st) {
  const { b, turn } = st, out = [];
  const enemy = -turn;
  for (let from = 0; from < 64; from++) {
    const pc = b[from]; if (pc === 0 || (pc > 0) !== (turn > 0)) continue;
    const t = Math.abs(pc), f = from & 7, r = from >> 3;
    if (t === P) {
      const dir = 8 * turn, homeRank = turn > 0 ? 1 : 6, lastRank = turn > 0 ? 7 : 0;
      const one = from + dir;
      if (b[one] === 0) {
        if ((one >> 3) === lastRank) for (const pr of [Q, R, B, N]) out.push({ from, to: one, promo: pr });
        else {
          out.push({ from, to: one });
          const two = from + 2 * dir;
          if (r === homeRank && b[two] === 0) out.push({ from, to: two, dbl: true });
        }
      }
      for (const df of [-1, 1]) {
        const nf = f + df; if (nf < 0 || nf > 7) continue;
        const to = one + df, tgt = b[to];
        if (tgt !== 0 && (tgt > 0) === (enemy > 0)) {
          if ((to >> 3) === lastRank) for (const pr of [Q, R, B, N]) out.push({ from, to, promo: pr, cap: true });
          else out.push({ from, to, cap: true });
        } else if (to === st.ep) out.push({ from, to, cap: true, epCap: true });
      }
    } else if (t === N || t === K) {
      for (const [df, dr] of (t === N ? KN : KDIR)) {
        const nf = f + df, nr = r + dr; if (nf < 0 || nf > 7 || nr < 0 || nr > 7) continue;
        const to = nf + 8 * nr, tgt = b[to];
        if (tgt === 0) out.push({ from, to });
        else if ((tgt > 0) === (enemy > 0)) out.push({ from, to, cap: true });
      }
      if (t === K) { // castling: rights + empty + transit not attacked
        const home = turn > 0 ? 0 : 56, rights = turn > 0 ? [1, 2] : [4, 8];
        if (from === home + 4) {
          if ((st.cast & rights[0]) && b[home + 5] === 0 && b[home + 6] === 0 && b[home + 7] === turn * R &&
              !isAttacked(b, home + 4, enemy) && !isAttacked(b, home + 5, enemy) && !isAttacked(b, home + 6, enemy))
            out.push({ from, to: home + 6, castle: 1 });
          if ((st.cast & rights[1]) && b[home + 3] === 0 && b[home + 2] === 0 && b[home + 1] === 0 && b[home] === turn * R &&
              !isAttacked(b, home + 4, enemy) && !isAttacked(b, home + 3, enemy) && !isAttacked(b, home + 2, enemy))
            out.push({ from, to: home + 2, castle: 2 });
        }
      }
    } else {
      const dirs = t === B ? BDIR : t === R ? RDIR : KDIR;
      for (const [df, dr] of dirs) {
        let nf = f + df, nr = r + dr;
        while (nf >= 0 && nf < 8 && nr >= 0 && nr < 8) {
          const to = nf + 8 * nr, tgt = b[to];
          if (tgt === 0) out.push({ from, to });
          else { if ((tgt > 0) === (enemy > 0)) out.push({ from, to, cap: true }); break; }
          nf += df; nr += dr;
        }
      }
    }
  }
  return out;
}

export function makeMove(st, m) {
  const { b } = st;
  const undo = { cap: 0, cast: st.cast, ep: st.ep };
  const pc = b[m.from];
  if (m.epCap) { const csq = m.to - 8 * st.turn; undo.cap = b[csq]; b[csq] = 0; }
  else if (b[m.to] !== 0) undo.cap = b[m.to];
  b[m.to] = m.promo ? st.turn * m.promo : pc;
  b[m.from] = 0;
  if (m.castle === 1) { const h = st.turn > 0 ? 0 : 56; b[h + 5] = b[h + 7]; b[h + 7] = 0; }
  if (m.castle === 2) { const h = st.turn > 0 ? 0 : 56; b[h + 3] = b[h]; b[h] = 0; }
  // castling rights
  if (Math.abs(pc) === K) st.cast &= st.turn > 0 ? ~3 : ~12;
  if (m.from === 0 || m.to === 0) st.cast &= ~2;
  if (m.from === 7 || m.to === 7) st.cast &= ~1;
  if (m.from === 56 || m.to === 56) st.cast &= ~8;
  if (m.from === 63 || m.to === 63) st.cast &= ~4;
  st.ep = m.dbl ? (m.from + m.to) / 2 : -1;
  st.turn = -st.turn;
  return undo;
}

export function unmakeMove(st, m, undo) {
  st.turn = -st.turn;
  const { b } = st;
  if (m.castle === 1) { const h = st.turn > 0 ? 0 : 56; b[h + 7] = b[h + 5]; b[h + 5] = 0; }
  if (m.castle === 2) { const h = st.turn > 0 ? 0 : 56; b[h] = b[h + 3]; b[h + 3] = 0; }
  b[m.from] = m.promo ? st.turn * P : b[m.to];
  b[m.to] = 0;
  if (m.epCap) b[m.to - 8 * st.turn] = undo.cap;
  else if (undo.cap !== 0) b[m.to] = undo.cap;
  st.cast = undo.cast; st.ep = undo.ep;
}

export function legalMovesNaive(st) {
  const out = [];
  const kingSq0 = st.b.indexOf(st.turn * K);
  for (const m of pseudoMoves(st)) {
    const undo = makeMove(st, m);
    const ksq = Math.abs(st.b[m.to]) === K ? m.to : kingSq0;
    if (!isAttacked(st.b, ksq, st.turn)) out.push(m); // st.turn flipped: now the enemy
    unmakeMove(st, m, undo);
  }
  return out;
}

// Fast path, same output list (same order): when not in check, a non-king move can
// only be illegal if it uncovers a slider line to the king, which requires the moved
// piece to be the first friendly piece on a king ray ("shield"), or an en-passant
// capture (two pawns leave a rank at once). Everything else skips make/test.
// King moves are tested with the king lifted off its origin square.
export function legalMoves(st) {
  const { b } = st, enemy = -st.turn;
  const ksq = b.indexOf(st.turn * K);
  const pseudo = pseudoMoves(st);
  if (isAttacked(b, ksq, enemy)) return legalMovesNaive(st);
  const shields = new Set();
  const kf = ksq & 7, kr = ksq >> 3;
  for (const [df, dr] of KDIR) {
    let nf = kf + df, nr = kr + dr;
    while (nf >= 0 && nf < 8 && nr >= 0 && nr < 8) {
      const pc = b[nf + 8 * nr];
      if (pc !== 0) { if ((pc > 0) === (st.turn > 0)) shields.add(nf + 8 * nr); break; }
      nf += df; nr += dr;
    }
  }
  const out = [];
  for (const m of pseudo) {
    if (m.castle) { out.push(m); continue; } // transit squares already attack-tested in gen
    if (Math.abs(b[m.from]) === K) {
      const saved = b[ksq]; b[ksq] = 0;
      if (!isAttacked(b, m.to, enemy)) out.push(m);
      b[ksq] = saved;
      continue;
    }
    if (m.epCap || shields.has(m.from)) {
      const undo = makeMove(st, m);
      if (!isAttacked(b, ksq, st.turn)) out.push(m);
      unmakeMove(st, m, undo);
      continue;
    }
    out.push(m);
  }
  return out;
}

const PIECE_OF = { K, Q, R, B, N };
// Parse one SAN token -> structured key. Returns null for non-move tokens.
export function parseSAN(tok) {
  let s = tok.replace(/[!?]+$/, "").replace(/[+#]$/, "");
  if (s === "O-O-O" || s === "0-0-0") return { castle: 2 };
  if (s === "O-O" || s === "0-0") return { castle: 1 };
  let promo = 0;
  const pm = s.match(/=([QRBN])$/); if (pm) { promo = PIECE_OF[pm[1]]; s = s.slice(0, -2); }
  const dm = s.match(/([a-h])([1-8])$/); if (!dm) return null;
  const to = (dm[1].charCodeAt(0) - 97) + 8 * (dm[2].charCodeAt(0) - 49);
  let head = s.slice(0, -2);
  const cap = head.includes("x"); head = head.replace("x", "");
  let piece = P, disF = -1, disR = -1;
  if (head.length && PIECE_OF[head[0]]) { piece = PIECE_OF[head[0]]; head = head.slice(1); }
  for (const ch of head) {
    if (ch >= "a" && ch <= "h") disF = ch.charCodeAt(0) - 97;
    else if (ch >= "1" && ch <= "8") disR = ch.charCodeAt(0) - 49;
  }
  return { piece, to, cap, promo, disF, disR };
}

// Find the index of the SAN token's move in the legal move list. -1 if none, -2 if ambiguous.
export function matchSAN(st, legal, tok) {
  const key = parseSAN(tok); if (!key) return -1;
  let found = -1, n = 0;
  for (let i = 0; i < legal.length; i++) {
    const m = legal[i];
    if (key.castle) { if (m.castle === key.castle) { found = i; n++; } continue; }
    if (m.castle) continue;
    if (Math.abs(st.b[m.from]) !== key.piece) continue;
    if (m.to !== key.to) continue;
    if (!!m.cap !== key.cap) continue;
    if ((m.promo || 0) !== key.promo) continue;
    if (key.disF >= 0 && (m.from & 7) !== key.disF) continue;
    if (key.disR >= 0 && (m.from >> 3) !== key.disR) continue;
    found = i; n++;
  }
  return n === 1 ? found : (n === 0 ? -1 : -2);
}

export function moveCoords(m) { return [m.from, m.to, m.promo || 0, m.castle || 0]; }
