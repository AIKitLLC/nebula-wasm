// Filmstrip thumbnails for search hits: render the frame at a given
// second straight out of a recording's block store. Decoders are cached
// per recording so rendering a strip of hits stays cheap.
// Browser-only (uses canvas); getDecoder(recId) must return (a promise
// of) a BlockDecoder for that recording.
export class ThumbStrip {
  constructor(getDecoder, { width = 176 } = {}) {
    this.getDecoder = getDecoder;
    this.width = width;
    this.cache = new Map(); // recId -> Promise<BlockDecoder>
    this._full = document.createElement("canvas");
    this._small = document.createElement("canvas");
  }

  _decoder(recId) {
    if (!this.cache.has(recId)) this.cache.set(recId, Promise.resolve(this.getDecoder(recId)));
    return this.cache.get(recId);
  }

  // -> dataURL (PNG) of the frame shown at `sec`, or null on failure.
  async thumbAt(recId, sec) {
    try {
      const dec = await this._decoder(recId);
      if (!dec) return null;
      const { width, height } = dec.meta;
      const full = this._full;
      full.width = width; full.height = height;
      const fctx = full.getContext("2d");
      const img = fctx.createImageData(width, height);
      dec.renderRGBA(dec.indexAtTime(sec), img.data);
      fctx.putImageData(img, 0, 0);
      const small = this._small;
      small.width = this.width;
      small.height = Math.max(1, Math.round(this.width * height / width));
      small.getContext("2d").drawImage(full, 0, 0, small.width, small.height);
      return small.toDataURL("image/png");
    } catch {
      return null;
    }
  }
}
