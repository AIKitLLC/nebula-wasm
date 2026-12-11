// Processing pipeline (browser): WebM blob -> adaptive frame selection ->
// block-skip store (RDB2) -> chapters -> thumbnails -> OCR -> package.
// Runs in the offscreen document after capture stops.
//
// v0.2 changes vs v0.1 (5 fps / 640 px slideshow):
//  - The WebM is decoded at up to DECODE_FPS (30) seek steps, but a frame
//    is only KEPT when it actually changed vs the last kept frame
//    (event-driven adaptive capture, src/codec.js selectAdaptiveFrames
//    rules applied inline so memory stays flat on long recordings).
//    Static stretches cost ~zero stored frames; bursts keep near-full
//    motion, each kept frame with its exact source timestamp.
//  - Width cap raised 640 -> 1280.
// Decode rate choice: seek-stepping is the pattern that works reliably
// in an offscreen document (requestVideoFrameCallback needs presented
// frames, which a hidden document may never produce). 30 fps stepping
// is the fastest rate that still resolves individual frames of typical
// screen motion; for very long recordings the candidate count is capped
// (MAX_CANDIDATES) by lowering the decode rate, never below MIN_FPS.
import { encodeAdaptive, expandFrame, blockChangeBitmap, BlockDecoder, ADAPTIVE, DEFAULTS } from "./codec.js";
import { segmentChaptersTimed } from "./chapters.js";
import { extractContentTags } from "./tags.js";
import { gzipBytes, buildRecording } from "./package.js";
import { ocrImageData, terminateOcr } from "./ocr.js";
import { planChapterOcrRegions } from "./ocr-regions.js";

export const DECODE_FPS = 30;
export const MAX_WIDTH = 1280;
const MAX_CANDIDATES = 5400; // ~3 min at 30 fps; longer recordings lower the decode rate
const MIN_DECODE_FPS = 10;

export function decodeFpsFor(durationSec) {
  if (!durationSec || durationSec * DECODE_FPS <= MAX_CANDIDATES) return DECODE_FPS;
  return Math.max(MIN_DECODE_FPS, Math.floor(MAX_CANDIDATES / durationSec));
}

// MediaRecorder WebM often reports duration=Infinity until you seek past
// the end once; this resolves the real duration.
function resolveDuration(video) {
  return new Promise((resolve) => {
    if (Number.isFinite(video.duration)) return resolve(video.duration);
    const onChange = () => {
      if (Number.isFinite(video.duration)) {
        video.removeEventListener("durationchange", onChange);
        resolve(video.duration);
      }
    };
    video.addEventListener("durationchange", onChange);
    video.currentTime = Number.MAX_SAFE_INTEGER;
    setTimeout(() => resolve(Number.isFinite(video.duration) ? video.duration : 0), 3000);
  });
}

function seekTo(video, t) {
  return new Promise((resolve, reject) => {
    const onSeeked = () => { cleanup(); resolve(); };
    const onError = () => { cleanup(); reject(new Error("video seek failed")); };
    const cleanup = () => {
      video.removeEventListener("seeked", onSeeked);
      video.removeEventListener("error", onError);
    };
    video.addEventListener("seeked", onSeeked);
    video.addEventListener("error", onError);
    video.currentTime = t;
  });
}

// Decode + adaptive-select in one pass. Returns kept frames only, with
// their source timestamps (ms, relative to recording start).
async function sampleFramesAdaptive(blob, onProgress) {
  const url = URL.createObjectURL(blob);
  try {
    const video = document.createElement("video");
    video.muted = true;
    video.src = url;
    await new Promise((res, rej) => {
      video.onloadedmetadata = res;
      video.onerror = () => rej(new Error("cannot decode recording (WebM)"));
    });
    const duration = await resolveDuration(video);
    if (!duration) throw new Error("recording has zero duration");
    const decodeFps = decodeFpsFor(duration);
    const scale = Math.min(1, MAX_WIDTH / video.videoWidth);
    const w = Math.max(16, Math.round(video.videoWidth * scale));
    const h = Math.max(16, Math.round(video.videoHeight * scale));
    const canvas = document.createElement("canvas");
    canvas.width = w; canvas.height = h;
    const ctx = canvas.getContext("2d", { willReadFrequently: true });

    const frames = [];
    const timestampsMs = [];
    let prevExp = null;
    let lastKeptT = -Infinity;
    const count = Math.max(1, Math.floor(duration * decodeFps));
    for (let i = 0; i < count; i++) {
      const tSec = i / decodeFps;
      await seekTo(video, tSec);
      ctx.drawImage(video, 0, 0, w, h);
      const img = ctx.getImageData(0, 0, w, h);
      const { exp } = expandFrame(img.data, w, h);
      const { changed, total } = blockChangeBitmap(exp, prevExp, w, h, DEFAULTS.blockSize, DEFAULTS.threshold);
      const tMs = Math.round(tSec * 1000);
      if (i === 0 || changed / total > ADAPTIVE.keepThreshold || tMs - lastKeptT >= ADAPTIVE.maxGapMs) {
        frames.push(img.data);
        timestampsMs.push(tMs);
        prevExp = exp;
        lastKeptT = tMs;
      }
      if (i % 60 === 0) onProgress(`decoding ${(tSec).toFixed(0)}s / ${duration.toFixed(0)}s — kept ${frames.length} frames`);
    }
    return { frames, timestampsMs, width: w, height: h, duration, decodeFps, candidateCount: count };
  } finally {
    URL.revokeObjectURL(url);
  }
}

function chapterThumbnails(decoder, meta, chapters) {
  const thumbs = {};
  const full = document.createElement("canvas");
  full.width = meta.width; full.height = meta.height;
  const fctx = full.getContext("2d");
  const img = fctx.createImageData(meta.width, meta.height);
  const small = document.createElement("canvas");
  small.width = 160; small.height = Math.max(1, Math.round(160 * meta.height / meta.width));
  const sctx = small.getContext("2d");
  for (const ch of chapters) {
    decoder.renderRGBA(ch.thumbFrame, img.data);
    fctx.putImageData(img, 0, 0);
    sctx.drawImage(full, 0, 0, small.width, small.height);
    thumbs[ch.index] = small.toDataURL("image/jpeg", 0.72);
  }
  return thumbs;
}

export async function processRecording(webmBlob, context, onProgress = () => {}) {
  onProgress("decoding + adaptive sampling");
  const { frames, timestampsMs, width, height, duration, decodeFps, candidateCount } =
    await sampleFramesAdaptive(webmBlob, onProgress);
  onProgress(`encoding ${frames.length} kept frames (of ${candidateCount} decoded)`);
  // v0.3: RDB3 scroll compensation on real captures (browser scroll is a
  // true compositor shift, unlike the re-rendered bench clips). Falls
  // back to plain block-skip per frame whenever no shift wins by >=20%.
  const { stream, meta, frameStats } = encodeAdaptive(frames, timestampsMs, width, height, decodeFps, { scroll: true });
  const streamGz = await gzipBytes(stream);
  const chapters = segmentChaptersTimed(frameStats, timestampsMs, duration);
  const decoder = new BlockDecoder(stream);
  const thumbnails = chapterThumbnails(decoder, meta, chapters);

  // Tag layer 4: OCR per chapter keyframe. Failure here never blocks the
  // recording — it just leaves the content layer empty (ocrStatus set).
  let ocrStatus = "unavailable";
  const ocrByChapter = [];
  const contentSet = new Set();
  const errorTags = [];
  try {
    onProgress("OCR");
    const img = new ImageData(width, height);
    for (const ch of chapters) {
      decoder.renderRGBA(ch.thumbFrame, img.data);
      const text = await ocrImageData(img);
      if (text.trim()) {
        ocrByChapter.push({ startSec: ch.startSec, text });
        const { tokens, errors } = extractContentTags(text);
        tokens.forEach((t) => contentSet.add(t));
        errors.forEach((e) => errorTags.push({ ...e, sec: ch.startSec }));
      }
    }
    // Changed-region OCR: per chapter, OCR only the blocks that changed
    // in the chapter's peak step (vs the previous stored frame) on that
    // peak frame — catches text that appears mid-chapter (toasts, error
    // lines) without re-OCRing whole frames. Planner measured on the
    // bench clips at 31.5% fewer OCR pixels than full-frame re-OCR
    // (test/ocr-regions.test.mjs). Any failure here keeps the keyframe
    // OCR above intact.
    try {
      const bx = Math.ceil(width / DEFAULTS.blockSize), by = Math.ceil(height / DEFAULTS.blockSize);
      const frameImg = new ImageData(width, height);
      const exps = [];
      for (let k = 0; k < frames.length; k++) {
        decoder.renderRGBA(k, frameImg.data);
        exps.push(expandFrame(frameImg.data, width, height).exp);
      }
      for (const ch of chapters) {
        const inChapter = [];
        for (let k = 0; k < frames.length; k++) {
          const t = timestampsMs[k] / 1000;
          if (t >= ch.startSec && t < ch.endSec && k > 0) inChapter.push(k);
        }
        if (!inChapter.length) continue;
        const bitmaps = inChapter.map((k) =>
          blockChangeBitmap(exps[k], exps[k - 1], width, height, DEFAULTS.blockSize, DEFAULTS.threshold).bitmap);
        const plan = planChapterOcrRegions(bitmaps, bx, by, width, height);
        if (!plan.rects.length || plan.peakIndex < 0) continue;
        const peakFrame = inChapter[plan.peakIndex];
        const peakSec = +(timestampsMs[peakFrame] / 1000).toFixed(2);
        decoder.renderRGBA(peakFrame, frameImg.data);
        for (const r of plan.rects.slice(0, 6)) {
          const crop = new Uint8ClampedArray(r.w * r.h * 4);
          for (let y = 0; y < r.h; y++) {
            const srcOff = ((r.y + y) * width + r.x) * 4;
            crop.set(frameImg.data.subarray(srcOff, srcOff + r.w * 4), y * r.w * 4);
          }
          const text = await ocrImageData(new ImageData(crop, r.w, r.h));
          if (text.trim()) {
            ocrByChapter.push({ startSec: peakSec, text });
            const { tokens, errors } = extractContentTags(text);
            tokens.forEach((t) => contentSet.add(t));
            errors.forEach((e) => errorTags.push({ ...e, sec: peakSec }));
          }
        }
      }
    } catch (regionErr) {
      console.warn("[replaydb] changed-region OCR failed:", regionErr);
    }
    ocrStatus = "ok";
  } catch (err) {
    console.warn("[replaydb] OCR failed:", err);
    ocrStatus = "error";
  } finally {
    await terminateOcr();
  }

  onProgress("saving");
  return buildRecording({
    id: "rec-" + Date.now().toString(36),
    context,
    meta: { ...meta, durationSec: duration, candidateFrames: candidateCount },
    chapters,
    tags: { content: [...contentSet], errors: errorTags },
    ocrByChapter,
    ocrStatus,
    thumbnails,
    streamGz,
    origBytes: webmBlob.size,
  });
}
