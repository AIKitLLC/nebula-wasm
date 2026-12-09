// Canvas replay player: reconstructs frames from the block store via
// BlockDecoder. It never touches the original WebM. Shared by the library
// page and demo.html.
//
// v0.2: playback follows the stored per-frame timestamps (RDB2 adaptive
// streams have irregular frame times — variable durations are honoured,
// so replay *feels* like the original recording instead of a uniform
// slideshow). RDB1 streams fall back to uniform fps timing.
// X-Ray mode overlays the current frame's changed blocks and reports
// live data stats (blocks changed, stored-stream bytes consumed so far
// vs the equivalent uncompressed bytes) — the recording watched as data.
import { BlockDecoder } from "./codec.js";

export class ReplayPlayer {
  constructor(canvas) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d");
    this.decoder = null;
    this.meta = null;
    this.playing = false;
    this.timeSec = 0;
    this.xray = false;
    this._raf = 0;
    this._lastTs = 0;
    this._curFrame = 0;
    this.onupdate = null; // (timeSec, playing, stats) => void
  }

  load(streamUint8, meta) {
    this.decoder = new BlockDecoder(streamUint8);
    // Recording-level meta (may carry durationSec) wins for duration;
    // frame timing always comes from the stream itself.
    this.meta = { ...this.decoder.meta, ...(meta || {}) };
    this.canvas.width = this.decoder.meta.width;
    this.canvas.height = this.decoder.meta.height;
    this._img = this.ctx.createImageData(this.decoder.meta.width, this.decoder.meta.height);
    this.timeSec = 0;
    this._draw(0);
    this._emit();
  }

  get durationSec() {
    if (this.meta?.durationSec) return this.meta.durationSec;
    return this.decoder ? this.decoder.durationMs / 1000 : 0;
  }

  // Live data readout for the frame currently on screen.
  stats() {
    if (!this.decoder) return null;
    const d = this.decoder;
    const i = this._curFrame;
    const bitmap = d.bitmapAt(i);
    let changed = 0;
    for (let b = 0; b < bitmap.length; b++) if (bitmap[b]) changed++;
    const frameBytes = d.meta.width * d.meta.height * 2; // one raw RGB565 frame
    const decodeFps = d.meta.fps || 1;
    // Candidate (source) frames elapsed by this frame's timestamp.
    const candidatesElapsed = Math.min(
      Math.round(this.durationSec * decodeFps),
      Math.floor(d.timestampsMs[i] / 1000 * decodeFps) + 1);
    return {
      frameIdx: i,
      frameCount: d.meta.frameCount,
      timestampMs: d.timestampsMs[i],
      changedBlocks: changed,
      totalBlocks: bitmap.length,
      streamBytes: d.dataBytesThrough(i),
      streamBytesTotal: d.dataBytesTotal,
      rawBytesEquiv: candidatesElapsed * frameBytes,
    };
  }

  setXray(on) {
    this.xray = !!on;
    if (this.decoder) { this._draw(this._curFrame); this._emit(); }
  }

  _draw(frameIdx) {
    if (!this.decoder) return;
    this._curFrame = frameIdx;
    this.decoder.renderRGBA(frameIdx, this._img.data);
    this.ctx.putImageData(this._img, 0, 0);
    if (this.xray) this._drawXray(frameIdx);
  }

  _drawXray(frameIdx) {
    const d = this.decoder;
    const { blockSize, blocksX, width, height } = d.meta;
    const bitmap = d.bitmapAt(frameIdx);
    this.ctx.fillStyle = "rgba(255, 106, 0, 0.34)";
    this.ctx.strokeStyle = "rgba(255, 140, 0, 0.55)";
    this.ctx.lineWidth = 1;
    for (let b = 0; b < bitmap.length; b++) {
      if (!bitmap[b]) continue;
      const x = (b % blocksX) * blockSize;
      const y = Math.floor(b / blocksX) * blockSize;
      const w = Math.min(blockSize, width - x);
      const h = Math.min(blockSize, height - y);
      this.ctx.fillRect(x, y, w, h);
      this.ctx.strokeRect(x + 0.5, y + 0.5, w - 1, h - 1);
    }
  }

  _emit() {
    if (this.onupdate) this.onupdate(this.timeSec, this.playing, this.stats());
  }

  play() {
    if (!this.decoder || this.playing) return;
    if (this.timeSec >= this.durationSec) this.timeSec = 0;
    this.playing = true;
    this._lastTs = performance.now();
    const step = (ts) => {
      if (!this.playing) return;
      this.timeSec += (ts - this._lastTs) / 1000;
      this._lastTs = ts;
      if (this.timeSec >= this.durationSec) {
        this.timeSec = this.durationSec;
        this.playing = false;
        this._draw(this.meta.frameCount - 1);
        this._emit();
        return;
      }
      this._draw(this.decoder.indexAtTime(this.timeSec));
      this._emit();
      this._raf = requestAnimationFrame(step);
    };
    this._raf = requestAnimationFrame(step);
    this._emit();
  }

  pause() {
    this.playing = false;
    cancelAnimationFrame(this._raf);
    this._emit();
  }

  seek(sec) {
    if (!this.decoder) return;
    this.timeSec = Math.max(0, Math.min(this.durationSec, sec));
    this._draw(this.decoder.indexAtTime(this.timeSec));
    this._emit();
  }

  destroy() {
    this.pause();
    this.decoder = null;
  }
}
