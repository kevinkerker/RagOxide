// Rectangles in the unit of a page (PDF points after crop box and rotation, image pixels
// after EXIF orientation), origin top left, like `BoundingBox` of kb-core.
import type { BoundingBox } from "$api";

export type Rect = BoundingBox;

export interface Size {
  width: number;
  height: number;
}

export const widthOf = (r: Rect) => r.right - r.left;
export const heightOf = (r: Rect) => r.bottom - r.top;

/** The smallest rectangle around all of `rects` (at least one). */
export function union(rects: Rect[]): Rect {
  return {
    left: Math.min(...rects.map((r) => r.left)),
    top: Math.min(...rects.map((r) => r.top)),
    right: Math.max(...rects.map((r) => r.right)),
    bottom: Math.max(...rects.map((r) => r.bottom)),
  };
}

/** `rect` grown by `by` on every side. */
export function inflate(rect: Rect, by: number): Rect {
  return {
    left: rect.left - by,
    top: rect.top - by,
    right: rect.right + by,
    bottom: rect.bottom + by,
  };
}

/** `rect` limited to the page; `null` if nothing of it lies on the page. */
export function clampTo(rect: Rect, page: Size): Rect | null {
  const left = Math.max(0, Math.min(rect.left, rect.right));
  const top = Math.max(0, Math.min(rect.top, rect.bottom));
  const right = Math.min(page.width, Math.max(rect.left, rect.right));
  const bottom = Math.min(page.height, Math.max(rect.top, rect.bottom));
  if (left > page.width || top > page.height || right < 0 || bottom < 0) return null;
  if (right < left || bottom < top) return null;
  return { left, top, right, bottom };
}

/** Whether two rectangles share area or touch. */
export function intersects(a: Rect, b: Rect): boolean {
  return a.left <= b.right && b.left <= a.right && a.top <= b.bottom && b.top <= a.bottom;
}

/** Whether the numbers are finite, so the box can be drawn at all. */
export function isFinite(rect: Rect): boolean {
  return [rect.left, rect.top, rect.right, rect.bottom].every(Number.isFinite);
}
