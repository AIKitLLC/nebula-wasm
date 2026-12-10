// ReplayDB block-skip codec — pure JS, no DOM, importable in Node and Chrome.
//
// Two stream formats share one block engine:
//   RDB1 (v0.1): uniform-fps frames, no timestamps.
//   RDB2 (v0.2): event-driven adaptive capture — only *kept* frames are
//     stored, each with its exact source timestamp (ms). Static periods
//     cost ~zero frames; active periods keep near-full motion.
//
// Block engine (mirrors the measured Python bench, screen_bench2.py
// "block+zlib"): frames are quantized to RGB565; the frame is split into
// 16x16 blocks; each stored frame carries a 1-byte-per-block bitmap plus
// the raw RGB565 payload of every block whose max per-channel change vs
// the *reconstructed* previous frame exceeds the threshold (8). Every
// `keyEvery`-th stored frame is a keyframe (all blocks stored), which
// bounds seek cost. The byte stream is gzip-compressed by the caller
// (CompressionStream in Chrome, node:zlib in tests) — gzip is a transport
// detail, not part of this module.
//
// RDB1 layout (little-endian):
//   char[4] "RDB1"
//   u32 width, u32 height, u32 frameCount, u32 fps
//   u16 blockSize, u16 threshold, u32 keyEvery, u32 blocksX, u32 blocksY
//   per frame: bitmap[blocksX*blocksY], then payloads of set blocks
//              (u16 RGB565 per pixel, row-major over the clipped block).
// RDB2 layout: same header except magic "RDB2", fps field = decode
// (candidate) fps, plus u32 durationMs after blocksY; per frame:
//   u32 timestampMs, bitmap[...], payloads...
// RDB3 layout (v0.3, scroll compensation): header identical to RDB2
// except magic "RDB3"; per frame:
//   u32 timestampMs, i16 scrollDy, bitmap[...], payloads...
// scrollDy != 0 means the prediction for this frame is the previously
// reconstructed frame shifted vertically by scrollDy pixels (positive =
// content moved DOWN: new row y comes from old row y - scrollDy). Only
// residual blocks (diff vs the shifted prediction) are stored; blocks
// intersecting the exposed strip (rows with no source) are always
// stored. Keyframes always have scrollDy = 0. Motivation: on Tony's real
// GitHub-scroll recording the RDB2 package (1.62 MB) lost to WebM
// (1.46 MB) — a pure scroll changes nearly every block under plain
// block-skip, but is ~free under a shifted prediction.

export const DEFAULTS = { blockSize: 16, threshold: 8, keyEvery: 20 };
// v0.2 adaptive defaults. keyEvery counts *stored* frames and stays at
// the v0.1 value of 20: measured on v3_dash, lengthening the GOP to 30
// dropped PSNR 92.6 -> 81.2 dB (sub-threshold drift accumulates over
// longer GOPs on continuously-redrawn regions) for no real size win.
// keepThreshold: fraction of blocks that must change (vs the last KEPT
// frame) for a candidate frame to be kept. 0.002 = 0.2% — inside the
// 0.1–0.5% tuning band; small edits accumulate against the last kept
// frame, so nothing is lost, it just lands in the next kept frame.
export const ADAPTIVE = { keepThreshold: 0.002, maxGapMs: 1000, keyEvery: 20 };

export function rgbTo565(r, g, b) {
  return ((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3);
}
export function expand565(v, out, o) {
  out[o] = ((v >> 11) & 31) << 3;
  out[o + 1] = ((v >> 5) & 63) << 2;
  out[o + 2] = (v & 31) << 3;
}

// Expand one RGBA frame into RGB565 space: {565: Uint16Array, exp:
// Uint8Array(px*3)} — exp is what block comparisons run against.
export function expandFrame(data, width, height) {
  const px = width * height;
  const s565 = new Uint16Array(px);
  const exp = new Uint8Array(px * 3);
  for (let i = 0; i < px; i++) {
    const v = rgbTo565(data[i * 4], data[i * 4 + 1], data[i * 4 + 2]);
    s565[i] = v;
    expand565(v, exp, i * 3);
  }
  return { s565, exp };
}

// Which blocks differ between two expanded frames (max per-channel diff
// > threshold in any pixel). prevExp === null means "everything changed".
export function blockChangeBitmap(curExp, prevExp, width, height, blockSize, threshold) {
  const bx = Math.ceil(width / blockSize);
  const by = Math.ceil(height / blockSize);
  const bitmap = new Uint8Array(bx * by);
  if (!prevExp) { bitmap.fill(1); return { bitmap, changed: bx * by, total: bx * by }; }
  let changed = 0;
  for (let bIdx = 0; bIdx < bx * by; bIdx++) {
    const blockX = (bIdx % bx) * blockSize;
    const blockY = Math.floor(bIdx / bx) * blockSize;
    const bw = Math.min(blockSize, width - blockX);
    const bh = Math.min(blockSize, height - blockY);
    let store = false;
    outer: for (let y = 0; y < bh; y++) {
      const row = (blockY + y) * width + blockX;
      for (let x = 0; x < bw; x++) {
        const o = (row + x) * 3;
        if (Math.abs(curExp[o] - prevExp[o]) > threshold ||
            Math.abs(curExp[o + 1] - prevExp[o + 1]) > threshold ||
            Math.abs(curExp[o + 2] - prevExp[o + 2]) > threshold) {
          store = true; break outer;
        }
      }
    }
    if (store) { bitmap[bIdx] = 1; changed++; }
  }
  return { bitmap, changed, total: bx * by };
}

// Detect a vertical scroll between the previous reconstructed frame
// (expanded RGB) and the current frame. Coarse-to-fine sampled search:
// dy in [-maxDy, maxDy] step 4, then ±3 refinement around the best.
// A sample (grid x step 8, y step 4) counts as mismatched when any
// channel differs by more than `threshold` — the same rule the block
// engine uses, so the score predicts changed-block counts.
// Returns { dy, mismatch } for the best dy (dy = 0 included as a
// candidate; callers compare against it). Cost is bounded: ~100
// candidates x ~4k samples on a 480x270 frame.
export function detectScrollDy(curExp, prevExp, width, height, threshold, maxDy = 160) {
  const stepX = 8, stepY = 4;
  const score = (dy) => {
    let bad = 0, n = 0;
    for (let y = 0; y < height; y += stepY) {
      const sy = y - dy;
      if (sy < 0 || sy >= height) continue; // exposed strip: no prediction
      const rowC = y * width, rowP = sy * width;
      for (let x = 0; x < width; x += stepX) {
        const o = (rowC + x) * 3, p = (rowP + x) * 3;
        n++;
        if (Math.abs(curExp[o] - prevExp[p]) > threshold ||
            Math.abs(curExp[o + 1] - prevExp[p + 1]) > threshold ||
            Math.abs(curExp[o + 2] - prevExp[p + 2]) > threshold) bad++;
      }
    }
    return n ? bad / n : 1;
  };
  let bestDy = 0, best = score(0);
  const lim = Math.min(maxDy, height - 1);
  for (let dy = -lim; dy <= lim; dy += 4) {
    if (dy === 0) continue;
    const s = score(dy);
    if (s < best) { best = s; bestDy = dy; }
  }
  if (bestDy !== 0) {
    for (let d = -3; d <= 3; d++) {
      const dy = bestDy + d;
      if (dy === 0 || Math.abs(dy) > lim) continue;
      const s = score(dy);
      if (s < best) { best = s; bestDy = dy; }
    }
  }
  return { dy: bestDy, mismatch: best, mismatch0: score(0) };
}

// Event-driven frame selection. frames: candidate RGBA frames sampled at
// the decode rate; timestampsMs[i]: source timestamp of candidate i.
// A candidate is KEPT when its changed-block ratio vs the last KEPT frame
// exceeds keepThreshold, or when maxGapMs has elapsed since the last kept
// frame (bounds replay staleness in near-static scenes; such a frame is
// nearly free to store). The first frame is always kept.
// Returns { keptIndices, keptTimestampsMs, ratios } — ratios[i] is the
// changed-block ratio of candidate i vs the last kept frame before it
// (1 for the first frame), for reporting/tests.
export function selectAdaptiveFrames(frames, timestampsMs, width, height, opts = {}) {
  const { blockSize, threshold, keepThreshold, maxGapMs } =
    { blockSize: DEFAULTS.blockSize, threshold: DEFAULTS.threshold, ...ADAPTIVE, ...opts };
  const keptIndices = [];
  const keptTimestampsMs = [];
  const ratios = new Float64Array(frames.length);
  let prevExp = null;
  let lastKeptT = -Infinity;
  for (let i = 0; i < frames.length; i++) {
    const { exp } = expandFrame(frames[i], width, height);
    const { changed, total } = blockChangeBitmap(exp, prevExp, width, height, blockSize, threshold);
    const ratio = changed / total;
    ratios[i] = ratio;
    const gap = timestampsMs[i] - lastKeptT;
    if (i === 0 || ratio > keepThreshold || gap >= maxGapMs) {
      keptIndices.push(i);
      keptTimestampsMs.push(timestampsMs[i]);
      prevExp = exp;
      lastKeptT = timestampsMs[i];
    }
  }
  return { keptIndices, keptTimestampsMs, ratios };
}

// Shared block encoder over an explicit list of frames.
// timestampsMs === null -> RDB1; otherwise RDB2 with those timestamps.
function encodeKept(frames, timestampsMs, width, height, fps, opts) {
  const { blockSize, threshold, keyEvery } = { ...DEFAULTS, ...opts };
  const bx = Math.ceil(width / blockSize);
  const by = Math.ceil(height / blockSize);
  const nBlocks = bx * by;
  const px = width * height;
  const isV2 = timestampsMs !== null;
  const isV3 = isV2 && !!opts.scroll;
  const durationMs = isV2 && frames.length
    ? timestampsMs[frames.length - 1] + (frames.length > 1 ? timestampsMs[1] - timestampsMs[0] : 0)
    : 0;

  const chunks = [];
  const headLen = 4 + 4 * 4 + 2 * 2 + 4 * 3 + (isV2 ? 4 : 0);
  const head = new DataView(new ArrayBuffer(headLen));
  let hp = 0;
  const magic = isV3 ? "RDB3" : isV2 ? "RDB2" : "RDB1";
  for (const c of magic) head.setUint8(hp++, c.charCodeAt(0));
  head.setUint32(hp, width, true); hp += 4;
  head.setUint32(hp, height, true); hp += 4;
  head.setUint32(hp, frames.length, true); hp += 4;
  head.setUint32(hp, fps, true); hp += 4;
  head.setUint16(hp, blockSize, true); hp += 2;
  head.setUint16(hp, threshold, true); hp += 2;
  head.setUint32(hp, keyEvery, true); hp += 4;
  head.setUint32(hp, bx, true); hp += 4;
  head.setUint32(hp, by, true); hp += 4;
  if (isV2) { head.setUint32(hp, durationMs, true); hp += 4; }
  chunks.push(new Uint8Array(head.buffer));

  // Reconstructed previous frame, in expanded-RGB565 space (r,g,b bytes).
  const prev = new Uint8Array(px * 3);
  const frameStats = [];

  const rowBytes = width * 3;
  for (let f = 0; f < frames.length; f++) {
    const { s565, exp } = expandFrame(frames[f], width, height);
    const isKey = f % keyEvery === 0;
    // RDB3 scroll compensation: pick a vertical shift for the prediction
    // when it cuts the changed-block count by at least 20% vs the plain
    // previous frame. `prev` is then replaced by the shifted prediction,
    // so the block loop below (and its prev-update on stored blocks)
    // works unchanged; blocks over the exposed strip are forced stored.
    let frameDy = 0;
    if (isV3 && !isKey) {
      const det = detectScrollDy(exp, prev, width, height, threshold);
      if (det.dy !== 0 && det.mismatch < det.mismatch0) {
        const plain = blockChangeBitmap(exp, prev, width, height, blockSize, threshold).changed;
        const pred = new Uint8Array(px * 3);
        if (det.dy > 0) pred.set(prev.subarray(0, (height - det.dy) * rowBytes), det.dy * rowBytes);
        else pred.set(prev.subarray(-det.dy * rowBytes), 0);
        const scrolled = blockChangeBitmap(exp, pred, width, height, blockSize, threshold).changed;
        if (scrolled < plain * 0.8) { prev.set(pred); frameDy = det.dy; }
      }
    }
    const exposedLo = frameDy > 0 ? 0 : frameDy < 0 ? height + frameDy : -1;
    const exposedHi = frameDy > 0 ? frameDy : frameDy < 0 ? height : -1;
    const bitmap = new Uint8Array(nBlocks);
    const payloads = [];
    let changed = 0;
    for (let bIdx = 0; bIdx < nBlocks; bIdx++) {
      const blockX = (bIdx % bx) * blockSize;
      const blockY = Math.floor(bIdx / bx) * blockSize;
      const bw = Math.min(blockSize, width - blockX);
      const bh = Math.min(blockSize, height - blockY);
      let store = isKey || (frameDy !== 0 && blockY < exposedHi && blockY + bh > exposedLo);
      if (!store) {
        outer: for (let y = 0; y < bh; y++) {
          const row = (blockY + y) * width + blockX;
          for (let x = 0; x < bw; x++) {
            const o = (row + x) * 3;
            if (Math.abs(exp[o] - prev[o]) > threshold ||
                Math.abs(exp[o + 1] - prev[o + 1]) > threshold ||
                Math.abs(exp[o + 2] - prev[o + 2]) > threshold) {
              store = true; break outer;
            }
          }
        }
      }
      if (store) {
        bitmap[bIdx] = 1;
        changed++;
        const buf = new Uint8Array(bw * bh * 2);
        const dv = new DataView(buf.buffer);
        let k = 0;
        for (let y = 0; y < bh; y++) {
          const row = (blockY + y) * width + blockX;
          for (let x = 0; x < bw; x++) {
            const p = row + x;
            dv.setUint16(k, s565[p], true); k += 2;
            prev[p * 3] = exp[p * 3];
            prev[p * 3 + 1] = exp[p * 3 + 1];
            prev[p * 3 + 2] = exp[p * 3 + 2];
          }
        }
        payloads.push(buf);
      }
    }
    if (isV2) {
      const ts = new Uint8Array(isV3 ? 6 : 4);
      const tdv = new DataView(ts.buffer);
      tdv.setUint32(0, timestampsMs[f] >>> 0, true);
      if (isV3) tdv.setInt16(4, frameDy, true);
      chunks.push(ts);
    }
    chunks.push(bitmap, ...payloads);
    frameStats.push({ changedBlocks: changed, totalBlocks: nBlocks, scrollDy: frameDy });
  }

  let total = 0;
  for (const c of chunks) total += c.length;
  const stream = new Uint8Array(total);
  let off = 0;
  for (const c of chunks) { stream.set(c, off); off += c.length; }
  const meta = { width, height, frameCount: frames.length, fps, blockSize, threshold, keyEvery, blocksX: bx, blocksY: by, format: magic };
  if (isV2) meta.durationMs = durationMs;
  return { stream, meta, frameStats };
}

// v0.1 entry point: uniform-fps frames -> RDB1 stream.
// Returns { stream, meta, frameStats: [{changedBlocks,totalBlocks}] }
export function encodeFrames(frames, width, height, fps, opts = {}) {
  return encodeKept(frames, null, width, height, fps, opts);
}

// v0.2 entry point: candidate frames + source timestamps -> adaptive
// selection -> RDB2 stream containing only the kept frames.
// Returns encodeFrames' shape plus { keptIndices, keptTimestampsMs,
// candidateCount, ratios }.
export function encodeAdaptive(frames, timestampsMs, width, height, decodeFps, opts = {}) {
  const sel = selectAdaptiveFrames(frames, timestampsMs, width, height, opts);
  const keptFrames = sel.keptIndices.map((i) => frames[i]);
  const encOpts = { ...opts };
  if (encOpts.keyEvery === undefined) encOpts.keyEvery = ADAPTIVE.keyEvery;
  const enc = encodeKept(keptFrames, sel.keptTimestampsMs, width, height, decodeFps, encOpts);
  return { ...enc, ...sel, candidateCount: frames.length };
}

export function parseHeader(stream) {
  const dv = new DataView(stream.buffer, stream.byteOffset, stream.byteLength);
  const magic = String.fromCharCode(stream[0], stream[1], stream[2], stream[3]);
  if (magic !== "RDB1" && magic !== "RDB2" && magic !== "RDB3") throw new Error("bad stream magic: " + magic);
  let p = 4;
  const rd = () => { const v = dv.getUint32(p, true); p += 4; return v; };
  const width = rd(), height = rd(), frameCount = rd(), fps = rd();
  const blockSize = dv.getUint16(p, true); p += 2;
  const threshold = dv.getUint16(p, true); p += 2;
  const keyEvery = rd(), blocksX = rd(), blocksY = rd();
  const meta = { width, height, frameCount, fps, blockSize, threshold, keyEvery, blocksX, blocksY, format: magic, headerBytes: p };
  if (magic === "RDB2" || magic === "RDB3") { meta.durationMs = rd(); meta.headerBytes = p; }
  return meta;
}

// Stateful decoder with keyframe-accelerated seek. Handles RDB1 + RDB2.
// Exposes per-frame timestamps, change bitmaps and stream-byte accounting
// (the X-Ray / "watch it as data" readouts).
export class BlockDecoder {
  constructor(stream) {
    this.meta = parseHeader(stream);
    this.stream = stream;
    this.dv = new DataView(stream.buffer, stream.byteOffset, stream.byteLength);
    const { blocksX, blocksY, width, height, blockSize, frameCount, fps } = this.meta;
    const isV2 = this.meta.format === "RDB2" || this.meta.format === "RDB3";
    this.prefixBytes = this.meta.format === "RDB3" ? 6 : isV2 ? 4 : 0;
    this.offsets = new Uint32Array(frameCount);
    this.timestampsMs = new Uint32Array(frameCount);
    let p = this.meta.headerBytes;
    for (let f = 0; f < frameCount; f++) {
      this.offsets[f] = p;
      if (isV2) { this.timestampsMs[f] = this.dv.getUint32(p, true); p += this.prefixBytes; }
      else this.timestampsMs[f] = Math.round((f * 1000) / fps);
      p += blocksX * blocksY;
      for (let b = 0; b < blocksX * blocksY; b++) {
        if (stream[this.offsets[f] + this.prefixBytes + b]) {
          const bw = Math.min(blockSize, width - (b % blocksX) * blockSize);
          const bh = Math.min(blockSize, height - Math.floor(b / blocksX) * blockSize);
          p += bw * bh * 2;
        }
      }
    }
    this.streamEnd = p;
    this.frame = new Uint16Array(width * height);
    this.current = -1; // frame index currently materialized in this.frame
  }

  get durationMs() {
    if (this.meta.durationMs) return this.meta.durationMs;
    const n = this.meta.frameCount;
    return n ? this.timestampsMs[n - 1] + Math.round(1000 / this.meta.fps) : 0;
  }

  // Index of the frame displayed at time tSec (last frame with ts <= t).
  indexAtTime(tSec) {
    const t = tSec * 1000;
    let lo = 0, hi = this.meta.frameCount - 1, ans = 0;
    while (lo <= hi) {
      const mid = (lo + hi) >> 1;
      if (this.timestampsMs[mid] <= t) { ans = mid; lo = mid + 1; } else hi = mid - 1;
    }
    return ans;
  }

  // The change bitmap of frame i (1 byte per block, 1 = stored/changed).
  bitmapAt(i) {
    const { blocksX, blocksY } = this.meta;
    const off = this.offsets[i] + this.prefixBytes;
    return this.stream.subarray(off, off + blocksX * blocksY);
  }

  // Scroll shift applied by frame i (RDB3 only; 0 for RDB1/RDB2).
  scrollDyAt(i) {
    if (this.meta.format !== "RDB3") return 0;
    return this.dv.getInt16(this.offsets[i] + 4, true);
  }

  // Raw stream bytes consumed from the start of frame data through the
  // end of frame i (header excluded) — the X-Ray "bytes so far" figure.
  dataBytesThrough(i) {
    const next = i + 1 < this.meta.frameCount ? this.offsets[i + 1] : this.streamEnd;
    return next - this.meta.headerBytes;
  }
  get dataBytesTotal() { return this.streamEnd - this.meta.headerBytes; }

  // Materialize frame i into this.frame (Uint16Array of RGB565).
  seek(i) {
    const { keyEvery, blocksX, blocksY, width, height, blockSize } = this.meta;
    if (i < this.current || this.current < 0 || Math.floor(i / keyEvery) !== Math.floor(this.current / keyEvery)) {
      // restart from the keyframe at or before i
      const k = Math.floor(i / keyEvery) * keyEvery;
      this.frame.fill(0);
      this.current = k - 1;
      this._applyRange(k, i, blocksX, blocksY, width, height, blockSize);
    } else if (i > this.current) {
      this._applyRange(this.current + 1, i, blocksX, blocksY, width, height, blockSize);
    }
    this.current = i;
    return this.frame;
  }

  _applyRange(from, to, blocksX, blocksY, width, height, blockSize) {
    for (let f = from; f <= to; f++) {
      // RDB3: shift the reconstructed frame before applying residuals.
      // Exposed rows are zeroed; the encoder always stores their blocks.
      const dy = this.scrollDyAt(f);
      if (dy !== 0) {
        if (dy > 0) {
          this.frame.copyWithin(dy * width, 0, (height - dy) * width);
          this.frame.fill(0, 0, dy * width);
        } else {
          this.frame.copyWithin(0, -dy * width, height * width);
          this.frame.fill(0, (height + dy) * width);
        }
      }
      let p = this.offsets[f] + this.prefixBytes;
      const bitmapOff = p;
      p += blocksX * blocksY;
      for (let b = 0; b < blocksX * blocksY; b++) {
        if (!this.stream[bitmapOff + b]) continue;
        const blockX = (b % blocksX) * blockSize;
        const blockY = Math.floor(b / blocksX) * blockSize;
        const bw = Math.min(blockSize, width - blockX);
        const bh = Math.min(blockSize, height - blockY);
        for (let y = 0; y < bh; y++) {
          const row = (blockY + y) * width + blockX;
          for (let x = 0; x < bw; x++) {
            this.frame[row + x] = this.dv.getUint16(p, true); p += 2;
          }
        }
      }
    }
  }

  // Render frame i into an ImageData-like {data:Uint8ClampedArray} RGBA buffer.
  renderRGBA(i, out) {
    const f = this.seek(i);
    for (let p = 0, n = f.length; p < n; p++) {
      expand565(f[p], out, p * 4);
      out[p * 4 + 3] = 255;
    }
    return out;
  }
}
