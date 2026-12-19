// The pages of a PDF or an image file behind one interface, so that excerpts, page map and
// whole pages draw both alike. The libraries load on first use (F-M16): pdf.js with the
// first PDF, the TIFF decoder with the first TIFF. Tests replace the engines (`useEngines`),
// because jsdom has neither a worker nor a canvas that draws.
import type { Page } from "$api";
import type { Rect, Size } from "../model/geometry";

/** Why a page shows its text instead of the picture. */
export type PageProblem = "pixels" | "decode";

/** A word of the text layer with its box in page units (tests of M13). */
export interface Word {
  text: string;
  box: Rect;
}

export interface PageSource {
  kind: "pdf" | "image";
  /** Number of pages of the delivered bytes. */
  count: number;
  /** Size of each page in page units (PDF points after crop box and rotation, image pixels). */
  sizes: (Size | null)[];
  /** A page that is not drawn (too many pixels, cannot be decoded), `null` if it is. */
  problem(page: number): PageProblem | null;
  /** Draws `clip` of `page` into `canvas` at `scale` canvas pixels per page unit. */
  draw(
    page: number,
    canvas: HTMLCanvasElement,
    clip: Rect,
    scale: number,
    signal: AbortSignal,
  ): Promise<void>;
  /** Words of a PDF page; images have none. */
  words?(page: number): Promise<Word[]>;
  /** Frees the document or the `blob:` addresses. */
  release(): void;
}

/** The environment cannot draw this kind of file (jsdom); the view shows the text. */
export class UnsupportedError extends Error {}

export interface Engines {
  pdf(bytes: ArrayBuffer): Promise<PageSource>;
  /** `pages` are the ingested pages, for the pixel limit (F-M24). */
  image(bytes: ArrayBuffer, pages: Page[]): Promise<PageSource>;
}

const defaults: Engines = {
  async pdf(bytes) {
    if (typeof Worker === "undefined") throw new UnsupportedError("no worker");
    const { openPdf } = await import("../pdf/engine");
    const pdf = await openPdf(bytes);
    return {
      kind: "pdf",
      count: pdf.pageCount,
      sizes: pdf.sizes,
      problem: (page) => (pdf.sizes[page - 1] ? null : "decode"),
      draw: (page, canvas, clip, scale, signal) => pdf.draw(page, canvas, clip, scale, signal),
      words: (page) => pdf.words(page),
      release: () => void pdf.destroy(),
    };
  },
  async image(bytes, pages) {
    if (typeof createImageBitmap === "undefined") throw new UnsupportedError("no image decoding");
    const { openImage } = await import("../image/load");
    const file = await openImage(bytes, pages);
    return {
      kind: "image",
      count: file.pages.length,
      sizes: file.pages.map((page) => page.size),
      problem: (page) => {
        const shown = file.pages[page - 1];
        return shown ? shown.problem : "decode";
      },
      async draw(page, canvas, clip, scale) {
        const picture = file.pages[page - 1]?.picture;
        if (!picture) throw new Error("no picture for this page");
        const context = canvas.getContext("2d");
        if (!context) throw new Error("no 2D canvas");
        context.imageSmoothingQuality = "high";
        const width = clip.right - clip.left;
        const height = clip.bottom - clip.top;
        // The browser draws the picture after EXIF orientation, the frame of the boxes.
        context.drawImage(
          picture,
          clip.left,
          clip.top,
          width,
          height,
          0,
          0,
          width * scale,
          height * scale,
        );
      },
      release: () => file.release(),
    };
  },
};

let engines: Engines = defaults;

/** Tests: replace the engines; without argument back to pdf.js and the image decoder. */
export function useEngines(next?: Engines): void {
  engines = next ?? defaults;
}

export function openSource(
  kind: "pdf" | "image",
  bytes: ArrayBuffer,
  pages: Page[],
): Promise<PageSource> {
  return kind === "pdf" ? engines.pdf(bytes) : engines.image(bytes, pages);
}
