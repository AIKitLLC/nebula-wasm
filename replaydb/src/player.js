// Canvas replay player: reconstructs frames from the block store via
// BlockDecoder. It never touches the original WebM. Shared by the library
// page and demo.html.
import { BlockDecoder } from "./codec.js";

export class ReplayPlayer {
  constructor(canvas) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d");
    this.decoder = null;
    this.meta = null;
    this.playing = false;
    this.timeSec = 0;
    this._raf = 0;
    this._lastTs = 0;
    this.onupdate = null; // (timeSec, playing) => void
  }

  load(streamUint8, meta) {
    this.decoder = new BlockDecoder(streamUint8);
    this.meta = meta || this.decoder.meta;
    this.canvas.width = this.meta.width;
    this.canvas.height = this.meta.height;
    this._img = this.ctx.createImageData(this.meta.width, this.meta.height);
    this.timeSec = 0;
    this._draw(0);
    this._emit();
  }

  get durationSec() {
    return this.meta ? this.meta.frameCount / this.meta.fps : 0;
  }

  _draw(frameIdx) {
    if (!this.decoder) return;
    this.decoder.renderRGBA(frameIdx, this._img.data);
    this.ctx.putImageData(this._img, 0, 0);
  }

  _emit() {
    if (this.onupdate) this.onupdate(this.timeSec, this.playing);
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
      this._draw(Math.min(this.meta.frameCount - 1, Math.floor(this.timeSec * this.meta.fps)));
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
    const f = Math.min(this.meta.frameCount - 1, Math.floor(this.timeSec * this.meta.fps));
    this._draw(f);
    this._emit();
  }

  destroy() {
    this.pause();
    this.decoder = null;
  }
}
