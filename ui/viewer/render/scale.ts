// Scale of excerpts and whole pages (F-M2, F-M4). 100 % is the true size: a PDF point is
// 96/72 CSS pixels, as in pdf.js; an image pixel is one CSS pixel.

/** Excerpts zoom at most this far (percent, F-M2). */
export const MAX_ZOOM = 300;
/** "+" and "−" move in steps of this many percent (F-M2). */
export const ZOOM_STEP = 25;
/** Zoom steps of "Ganze Seite" in percent (F-M4: 50 to 200 %). */
export const PAGE_ZOOMS = [50, 75, 100, 125, 150, 175, 200] as const;

export function unitOf(kind: "pdf" | "image"): number {
  return kind === "pdf" ? 96 / 72 : 1;
}

/** CSS pixels per page unit: fitted (`zoom` `null`) or `zoom` percent, never below fitted. */
export function cssScaleOf(kind: "pdf" | "image", fit: number, zoom: number | null): number {
  const most = (MAX_ZOOM / 100) * unitOf(kind);
  const fitted = Math.min(fit, most);
  if (zoom === null) return fitted;
  return Math.min(Math.max(fitted, (zoom / 100) * unitOf(kind)), most);
}

/** Percent of a scale, rounded. */
export function percentOf(kind: "pdf" | "image", scale: number): number {
  return Math.round((scale / unitOf(kind)) * 100);
}

/** The zoom after "+": the next step above what is shown; `null` if 300 % is reached. */
export function zoomIn(shown: number): number | null {
  const next = (Math.floor(shown / ZOOM_STEP) + 1) * ZOOM_STEP;
  return shown >= MAX_ZOOM ? null : Math.min(next, MAX_ZOOM);
}

/** The zoom after "−": the step below; `null` (fitted) once that is not above the fit. */
export function zoomOut(zoom: number, fitted: number): number | null {
  const next = (Math.ceil(zoom / ZOOM_STEP) - 1) * ZOOM_STEP;
  return next <= fitted ? null : next;
}
