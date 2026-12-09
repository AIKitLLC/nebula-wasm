// Package pack/unpack for the browser: gzip via CompressionStream /
// DecompressionStream (built into Chrome). The Node test uses node:zlib,
// which produces/consumes the identical gzip format.

export async function gzipBytes(uint8) {
  const cs = new CompressionStream("gzip");
  const writer = cs.writable.getWriter();
  writer.write(uint8);
  writer.close();
  const out = await new Response(cs.readable).arrayBuffer();
  return new Uint8Array(out);
}

export async function gunzipBytes(uint8) {
  const ds = new DecompressionStream("gzip");
  const writer = ds.writable.getWriter();
  writer.write(uint8);
  writer.close();
  const out = await new Response(ds.readable).arrayBuffer();
  return new Uint8Array(out);
}

// Assemble the stored recording object (stream kept as a Blob for IndexedDB).
export function buildRecording({ id, context, meta, chapters, tags, ocrByChapter, ocrStatus, thumbnails, streamGz, origBytes }) {
  return {
    id,
    createdAt: Date.now(),
    title: context.title || context.url || "Untitled recording",
    context,
    meta, // codec meta: width/height/fps/frameCount + durationSec
    chapters,
    tags, // {content: [...], errors: [{keyword,count,sec,snippet}]}
    ocrByChapter, // [{startSec, text}] — empty when OCR did not run
    ocrStatus, // "ok" | "unavailable" | "error"
    thumbnails, // {chapterIndex: dataURL}
    origBytes,
    storedBytes: streamGz.length,
    streamBlob: new Blob([streamGz], { type: "application/gzip" }),
  };
}
