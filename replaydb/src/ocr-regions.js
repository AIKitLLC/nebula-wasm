// Changed-region OCR planner — pure JS, no DOM, importable in Node and Chrome.
//
// Why: tag layer 4 used to OCR only each chapter's keyframe, full-frame.
// Text that appears mid-chapter (a toast, an error line, a terminal tail)
// and is gone by the next chapter never reached the search index, while
// full-frame OCR spends most of its pixels on regions that never change.
//
// This module plans the extra work from the codec's own block-change
// bitmaps (16x16 blocks, same bitmap blockChangeBitmap produces):
//   1. For a chapter, take each stored frame's bitmap vs the PREVIOUS
//      stored frame and pick the peak frame (most changed blocks) —
//      that is the step where the most new content appeared at once.
//      (A union over the whole chapter was measured first and rejected:
//      on the v2_code bench clip the viewport re-renders accumulate to
//      100% of the frame, which saves nothing.)
//   2. Group the peak bitmap into 4-connected components, drop specks
//      (< MIN_BLOCKS blocks — cursor blink, clock digits, noise).
//   3. Pad each component by PAD_BLOCKS blocks (text lines sit next to
//      the pixels that changed), merge overlapping padded boxes, and
//      emit pixel rectangles.
// The caller OCRs those rectangles on the peak frame instead of
// re-OCRing a whole frame. Rectangles are also a cost bound: their
// total area is the OCR pixel budget, reported by the tests.

export const OCR_REGION = {
  blockSize: 16,
  minBlocks: 3, // components smaller than this are specks, not text regions
  padBlocks: 1,
  minChangedFraction: 0.01, // chapter must change >=1% of blocks vs keyframe
};

// Connected components (4-connectivity) over a block bitmap.
// bitmap: Uint8Array(bx*by) of 0/1. Returns [{blocks, minBx, minBy, maxBx, maxBy}].
export function blockComponents(bitmap, bx, by) {
  const seen = new Uint8Array(bx * by);
  const comps = [];
  const stack = [];
  for (let i = 0; i < bx * by; i++) {
    if (!bitmap[i] || seen[i]) continue;
    let blocks = 0, minBx = bx, minBy = by, maxBx = -1, maxBy = -1;
    stack.length = 0; stack.push(i); seen[i] = 1;
    while (stack.length) {
      const cur = stack.pop();
      const cx = cur % bx, cy = Math.floor(cur / bx);
      blocks++;
      if (cx < minBx) minBx = cx; if (cx > maxBx) maxBx = cx;
      if (cy < minBy) minBy = cy; if (cy > maxBy) maxBy = cy;
      if (cx > 0 && bitmap[cur - 1] && !seen[cur - 1]) { seen[cur - 1] = 1; stack.push(cur - 1); }
      if (cx < bx - 1 && bitmap[cur + 1] && !seen[cur + 1]) { seen[cur + 1] = 1; stack.push(cur + 1); }
      if (cy > 0 && bitmap[cur - bx] && !seen[cur - bx]) { seen[cur - bx] = 1; stack.push(cur - bx); }
      if (cy < by - 1 && bitmap[cur + bx] && !seen[cur + bx]) { seen[cur + bx] = 1; stack.push(cur + bx); }
    }
    comps.push({ blocks, minBx, minBy, maxBx, maxBy });
  }
  return comps;
}

// Plan OCR rectangles for one chapter.
// bitmaps: array of block bitmaps (Uint8Array, bx*by), one per stored
// frame in the chapter, each computed vs the previous stored frame.
// The peak bitmap (most set blocks) is the one planned on.
// Returns { rects: [{x,y,w,h}], changedBlocks, totalBlocks, changedFraction,
//           keptBlocks, areaFraction, peakIndex } — rects in pixels,
// clipped to the frame; areaFraction = sum(rect areas) / frame area
// (the OCR cost ratio vs one full-frame pass). Empty rects when even
// the peak step barely changed.
export function planChapterOcrRegions(bitmaps, bx, by, width, height, opts = {}) {
  const blockSize = opts.blockSize ?? OCR_REGION.blockSize;
  const minBlocks = opts.minBlocks ?? OCR_REGION.minBlocks;
  const pad = opts.padBlocks ?? OCR_REGION.padBlocks;
  const minFrac = opts.minChangedFraction ?? OCR_REGION.minChangedFraction;
  const totalBlocks = bx * by;
  let union = new Uint8Array(totalBlocks);
  let changedBlocks = 0, peakIndex = -1;
  bitmaps.forEach((bm, idx) => {
    let n = 0;
    for (let i = 0; i < totalBlocks; i++) if (bm[i]) n++;
    if (n > changedBlocks) { changedBlocks = n; union = bm; peakIndex = idx; }
  });
  const changedFraction = totalBlocks ? changedBlocks / totalBlocks : 0;
  if (changedFraction < minFrac) {
    return { rects: [], changedBlocks, totalBlocks, changedFraction, keptBlocks: 0, areaFraction: 0, peakIndex };
  }
  const comps = blockComponents(union, bx, by).filter((c) => c.blocks >= minBlocks);
  // Pad in block space, convert to pixels, clip, then merge overlaps.
  let rects = comps.map((c) => {
    const x0 = Math.max(0, (c.minBx - pad) * blockSize);
    const y0 = Math.max(0, (c.minBy - pad) * blockSize);
    const x1 = Math.min(width, (c.maxBx + 1 + pad) * blockSize);
    const y1 = Math.min(height, (c.maxBy + 1 + pad) * blockSize);
    return { x: x0, y: y0, w: x1 - x0, h: y1 - y0, blocks: c.blocks };
  });
  rects.sort((a, b) => a.y - b.y || a.x - b.x);
  const merged = [];
  for (const r of rects) {
    const hit = merged.find((m) =>
      r.x < m.x + m.w && m.x < r.x + r.w && r.y < m.y + m.h && m.y < r.y + r.h);
    if (hit) {
      const x1 = Math.max(hit.x + hit.w, r.x + r.w);
      const y1 = Math.max(hit.y + hit.h, r.y + r.h);
      hit.x = Math.min(hit.x, r.x); hit.y = Math.min(hit.y, r.y);
      hit.w = x1 - hit.x; hit.h = y1 - hit.y; hit.blocks += r.blocks;
    } else merged.push({ ...r });
  }
  const keptBlocks = comps.reduce((s, c) => s + c.blocks, 0);
  const area = merged.reduce((s, r) => s + r.w * r.h, 0);
  return {
    rects: merged.map(({ x, y, w, h }) => ({ x, y, w, h })),
    changedBlocks, totalBlocks, changedFraction, keptBlocks, peakIndex,
    areaFraction: width * height ? area / (width * height) : 0,
  };
}
