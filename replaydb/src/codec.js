// ReplayDB block-skip codec — pure JS, no DOM, importable in Node and Chrome.
//
// Format mirrors the measured Python bench (nebula-wasm/video/screen_bench2.py,
// "block+zlib"): frames are quantized to RGB565; the frame is split into
// 16x16 blocks; each frame stores a 1-byte-per-block bitmap plus the raw
// RGB565 payload of every block whose max per-channel change vs the
// *reconstructed* previous frame exceeds the threshold (8). Every
// `keyEvery`-th frame is a keyframe (all blocks stored). The byte stream is
// then gzip-compressed by the caller (CompressionStream in Chrome,
// node:zlib in tests) — gzip is a transport detail, not part of this module.
//
// Stream layout (little-endian):
//   char[4]  magic "RDB1"
//   u32 width, u32 height, u32 frameCount, u32 fps
//   u16 blockSize, u16 threshold, u32 keyEvery, u32 blocksX, u32 blocksY
//   per frame: bitmap[blocksX*blocksY] (0/1 bytes), then for each set block
//              in raster order: block pixels as u16 RGB565, row-major over
//              the block's clipped region.

export const DEFAULTS = { blockSize: 16, threshold: 8, keyEvery: 20 };

export function rgbTo565(r, g, b) {
  return ((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3);
}
export function expand565(v, out, o) {
  out[o] = ((v >> 11) & 31) << 3;
  out[o + 1] = ((v >> 5) & 63) << 2;
  out[o + 2] = (v & 31) << 3;
}

// frames: array of Uint8ClampedArray/Uint8Array RGBA buffers, all width*height*4.
// Returns { stream: Uint8Array, meta, frameStats: [{changedBlocks,totalBlocks}] }
export function encodeFrames(frames, width, height, fps, opts = {}) {
  const { blockSize, threshold, keyEvery } = { ...DEFAULTS, ...opts };
  const bx = Math.ceil(width / blockSize);
  const by = Math.ceil(height / blockSize);
  const nBlocks = bx * by;
  const px = width * height;

  const chunks = [];
  const head = new DataView(new ArrayBuffer(4 + 4 * 4 + 2 * 2 + 4 * 3));
  let hp = 0;
  for (const c of "RDB1") head.setUint8(hp++, c.charCodeAt(0));
  head.setUint32(hp, width, true); hp += 4;
  head.setUint32(hp, height, true); hp += 4;
  head.setUint32(hp, frames.length, true); hp += 4;
  head.setUint32(hp, fps, true); hp += 4;
  head.setUint16(hp, blockSize, true); hp += 2;
  head.setUint16(hp, threshold, true); hp += 2;
  head.setUint32(hp, keyEvery, true); hp += 4;
  head.setUint32(hp, bx, true); hp += 4;
  head.setUint32(hp, by, true); hp += 4;
  chunks.push(new Uint8Array(head.buffer));

  // Reconstructed previous frame, in expanded-RGB565 space (r,g,b bytes).
  const prev = new Uint8Array(px * 3);
  const cur565 = new Uint16Array(px);
  const curExp = new Uint8Array(px * 3);
  const frameStats = [];

  for (let f = 0; f < frames.length; f++) {
    const data = frames[f];
    for (let i = 0, n = px; i < n; i++) {
      const v = rgbTo565(data[i * 4], data[i * 4 + 1], data[i * 4 + 2]);
      cur565[i] = v;
      expand565(v, curExp, i * 3);
    }
    const isKey = f % keyEvery === 0;
    const bitmap = new Uint8Array(nBlocks);
    const payloads = [];
    let changed = 0;
    for (let bIdx = 0; bIdx < nBlocks; bIdx++) {
      const blockX = (bIdx % bx) * blockSize;
      const blockY = Math.floor(bIdx / bx) * blockSize;
      const bw = Math.min(blockSize, width - blockX);
      const bh = Math.min(blockSize, height - blockY);
      let store = isKey;
      if (!store) {
        outer: for (let y = 0; y < bh; y++) {
          const row = (blockY + y) * width + blockX;
          for (let x = 0; x < bw; x++) {
            const o = (row + x) * 3;
            if (Math.abs(curExp[o] - prev[o]) > threshold ||
                Math.abs(curExp[o + 1] - prev[o + 1]) > threshold ||
                Math.abs(curExp[o + 2] - prev[o + 2]) > threshold) {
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
            dv.setUint16(k, cur565[p], true); k += 2;
            prev[p * 3] = curExp[p * 3];
            prev[p * 3 + 1] = curExp[p * 3 + 1];
            prev[p * 3 + 2] = curExp[p * 3 + 2];
          }
        }
        payloads.push(buf);
      }
    }
    chunks.push(bitmap, ...payloads);
    frameStats.push({ changedBlocks: changed, totalBlocks: nBlocks });
  }

  let total = 0;
  for (const c of chunks) total += c.length;
  const stream = new Uint8Array(total);
  let off = 0;
  for (const c of chunks) { stream.set(c, off); off += c.length; }
  return {
    stream,
    meta: { width, height, frameCount: frames.length, fps, blockSize, threshold, keyEvery, blocksX: bx, blocksY: by },
    frameStats,
  };
}

export function parseHeader(stream) {
  const dv = new DataView(stream.buffer, stream.byteOffset, stream.byteLength);
  const magic = String.fromCharCode(stream[0], stream[1], stream[2], stream[3]);
  if (magic !== "RDB1") throw new Error("bad stream magic: " + magic);
  let p = 4;
  const rd = () => { const v = dv.getUint32(p, true); p += 4; return v; };
  const width = rd(), height = rd(), frameCount = rd(), fps = rd();
  const blockSize = dv.getUint16(p, true); p += 2;
  const threshold = dv.getUint16(p, true); p += 2;
  const keyEvery = rd(), blocksX = rd(), blocksY = rd();
  return { width, height, frameCount, fps, blockSize, threshold, keyEvery, blocksX, blocksY, headerBytes: p };
}

// Stateful decoder with keyframe-accelerated seek.
export class BlockDecoder {
  constructor(stream) {
    this.meta = parseHeader(stream);
    this.stream = stream;
    this.dv = new DataView(stream.buffer, stream.byteOffset, stream.byteLength);
    // Index frame offsets once (walk bitmaps + payload sizes).
    const { blocksX, blocksY, width, height, blockSize, frameCount } = this.meta;
    this.offsets = new Uint32Array(frameCount);
    let p = this.meta.headerBytes;
    for (let f = 0; f < frameCount; f++) {
      this.offsets[f] = p;
      p += blocksX * blocksY;
      for (let b = 0; b < blocksX * blocksY; b++) {
        if (stream[this.offsets[f] + b]) {
          const bw = Math.min(blockSize, width - (b % blocksX) * blockSize);
          const bh = Math.min(blockSize, height - Math.floor(b / blocksX) * blockSize);
          p += bw * bh * 2;
        }
      }
    }
    this.frame = new Uint16Array(width * height);
    this.current = -1; // frame index currently materialized in this.frame
  }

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
      let p = this.offsets[f];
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
