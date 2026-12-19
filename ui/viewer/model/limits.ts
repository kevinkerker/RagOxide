// Limits of the document view for large files (ADR 0221, F-M24). Provisional; decided
// anew in phase 2, step 4. 1 MB = 1,000,000 bytes.

/** Largest PDF whose bytes the view asks for. */
export const MAX_PDF_BYTES = 200_000_000;
/** Largest image file (PNG, JPEG, TIFF) whose bytes the view asks for. */
export const MAX_IMAGE_BYTES = 100_000_000;
/** Largest image page the view decodes, by `Page.width × Page.height`. */
export const MAX_IMAGE_PIXELS = 200_000_000;

/** Whether the file of `format` with `sizeBytes` is too large to load; `null` size loads. */
export function tooLarge(format: "pdf" | "image", sizeBytes: number | null): boolean {
  if (sizeBytes === null) return false;
  return sizeBytes > (format === "pdf" ? MAX_PDF_BYTES : MAX_IMAGE_BYTES);
}

/** Whether an image page of this size is too large to decode. */
export function tooManyPixels(width: number, height: number): boolean {
  return width * height > MAX_IMAGE_PIXELS;
}
