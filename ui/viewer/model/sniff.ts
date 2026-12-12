// The image format comes from the first bytes, not from the file name (F-M17): a `.tif`
// can hold a PNG when the file was replaced after ingestion.
export type ImageKind = "png" | "jpeg" | "tiff";

const SIGNATURES: [ImageKind, number[]][] = [
  ["png", [0x89, 0x50, 0x4e, 0x47]],
  ["jpeg", [0xff, 0xd8, 0xff]],
  ["tiff", [0x49, 0x49, 0x2a, 0x00]],
  ["tiff", [0x4d, 0x4d, 0x00, 0x2a]],
];

/** The kind of image in `bytes`; `null` for anything else, BigTIFF included. */
export function imageKindOf(bytes: ArrayBuffer): ImageKind | null {
  const head = new Uint8Array(bytes, 0, Math.min(4, bytes.byteLength));
  for (const [kind, signature] of SIGNATURES) {
    if (signature.every((byte, i) => head[i] === byte)) return kind;
  }
  return null;
}
