// Sharp and bounded (M14): a canvas has at least CSS size × devicePixelRatio pixels and at
// most 16 megapixels; a larger area is drawn as horizontal bands, each its own canvas.
import type { Rect } from "../model/geometry";

/** Pixels of one canvas at most. */
export const MAX_CANVAS_PIXELS = 16_000_000;

export interface Band {
  /** Part of the page in page units. */
  clip: Rect;
  /** Canvas pixels. */
  width: number;
  height: number;
  /** Place and height in CSS pixels inside the drawn area. */
  top: number;
  cssHeight: number;
}

/**
 * Bands for drawing `clip` at `cssScale` CSS pixels per page unit on a screen with `ratio`
 * device pixels per CSS pixel.
 */
export function bandsOf(clip: Rect, cssScale: number, ratio: number): Band[] {
  const scale = cssScale * ratio;
  const width = Math.max(1, Math.ceil((clip.right - clip.left) * scale));
  const height = Math.max(1, Math.ceil((clip.bottom - clip.top) * scale));
  const rows = Math.max(1, Math.floor(MAX_CANVAS_PIXELS / width));
  const bands: Band[] = [];
  for (let y = 0; y < height; y += rows) {
    const h = Math.min(rows, height - y);
    bands.push({
      clip: {
        left: clip.left,
        right: clip.right,
        top: clip.top + y / scale,
        bottom: clip.top + (y + h) / scale,
      },
      width,
      height: h,
      top: y / ratio,
      cssHeight: h / ratio,
    });
  }
  return bands;
}
