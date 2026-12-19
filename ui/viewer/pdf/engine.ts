// pdf.js inside the Content Security Policy of the app (ADR 0217, F-M22). Loaded only
// through `render/source.ts` when the first PDF is shown (F-M16), never at the start of the app.
//
//   worker        own file of the bundle (`?url`), worker-src 'self'
//   fetch         none: useWorkerFetch false, character maps and standard fonts come from
//                 the bundle through BundledData (ADR 0219)
//   WebAssembly   none: useWasm false; the decoders for CCITT, JBIG2 and JPEG 2000 are
//                 imported from assets/pdfjs/ next to the page (ADR 0218, vite.config.ts)
//   active parts  no XFA, no scripting, no annotation layer: the page is only drawn
import {
  AnnotationMode,
  getDocument,
  GlobalWorkerOptions,
  type PDFDocumentProxy,
  VerbosityLevel,
} from "pdfjs-dist";
import workerSrc from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import { CMAPS, STANDARD_FONTS } from "./binary-data";
import type { Rect } from "../model/geometry";
import type { Word } from "../render/source";

GlobalWorkerOptions.workerSrc = workerSrc;

/** Where the decoders lie, relative to the page (F-M22). */
export const DECODER_PATH = "assets/pdfjs/";

/** Decodes the data URL of an inlined file. */
function bytesOf(dataUrl: string): Uint8Array {
  const binary = atob(dataUrl.slice(dataUrl.indexOf(",") + 1));
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

/** What BundledData handed out, for tests (M17): `kind/filename`. */
export const delivered: string[] = [];

/**
 * The `BinaryDataFactory` of pdf.js: character maps and standard fonts from the bundle,
 * no fetch. pdf.js constructs it with URLs it does not need here, so it ignores them.
 */
class BundledData {
  async fetch({ kind, filename }: { kind: string; filename: string }): Promise<Uint8Array> {
    const table = kind === "cMapUrl" ? CMAPS : kind === "standardFontDataUrl" ? STANDARD_FONTS : {};
    const load = Object.hasOwn(table, filename) ? table[filename] : undefined;
    if (!load) throw new Error(`no bundled ${kind} data ${filename}`);
    const bytes = bytesOf((await load()).default);
    delivered.push(`${kind}/${filename}`);
    return bytes;
  }
}

/** The options of `getDocument` (F-M22), apart from the data. */
export function documentOptions() {
  return {
    useWorkerFetch: false,
    useWasm: false,
    BinaryDataFactory: BundledData,
    wasmUrl: new URL(DECODER_PATH, document.baseURI).href,
    // The bundled standard fonts instead of local ones: the same picture on every machine.
    useSystemFonts: false,
    enableXfa: false,
    stopAtErrors: false,
    // Quirks of a document (an unknown colour space) are no warnings of the app; errors stay.
    verbosity: VerbosityLevel.ERRORS,
  };
}

let open = 0;

/** PDF documents open right now, for tests (M46). */
export function openDocuments(): number {
  return open;
}

export interface PdfFile {
  pageCount: number;
  /** Size of each page in points after crop box and rotation, `null` for a damaged page. */
  sizes: ({ width: number; height: number } | null)[];
  /** Draws `clip` of a page at `scale` canvas pixels per point; `signal` cancels. */
  draw(
    page: number,
    canvas: HTMLCanvasElement,
    clip: Rect,
    scale: number,
    signal: AbortSignal,
  ): Promise<void>;
  words(page: number): Promise<Word[]>;
  destroy(): Promise<void>;
}

/** Opens a PDF from its bytes; the bytes are copied, the caller keeps them. */
export async function openPdf(bytes: ArrayBuffer): Promise<PdfFile> {
  const task = getDocument({ ...documentOptions(), data: new Uint8Array(bytes.slice(0)) });
  open += 1;
  let pdf: PDFDocumentProxy;
  try {
    pdf = await task.promise;
  } catch (error) {
    open -= 1;
    await task.destroy();
    throw error;
  }
  // Sizes of all pages up front: excerpts, page map and the layout of whole pages need them.
  const sizes = await Promise.all(
    Array.from({ length: pdf.numPages }, async (_, i) => {
      try {
        const viewport = (await pdf.getPage(i + 1)).getViewport({ scale: 1 });
        return { width: viewport.width, height: viewport.height };
      } catch {
        // A damaged page: the view shows its text instead (M19).
        return null;
      }
    }),
  );
  let destroyed = false;
  return {
    pageCount: pdf.numPages,
    sizes,
    async draw(page, canvas, clip, scale, signal) {
      const proxy = await pdf.getPage(page);
      signal.throwIfAborted();
      const viewport = proxy.getViewport({ scale });
      // The viewport maps the page (crop box, rotation) to pixels from its top left corner;
      // the shift moves the clip to the canvas origin.
      const task = proxy.render({
        canvas,
        viewport,
        transform: [1, 0, 0, 1, -clip.left * scale, -clip.top * scale],
        annotationMode: AnnotationMode.ENABLE,
      });
      const cancel = () => task.cancel();
      signal.addEventListener("abort", cancel);
      try {
        await task.promise;
      } finally {
        signal.removeEventListener("abort", cancel);
      }
    },
    async words(page) {
      const proxy = await pdf.getPage(page);
      const viewport = proxy.getViewport({ scale: 1 });
      const content = await proxy.getTextContent();
      const words: Word[] = [];
      for (const item of content.items) {
        if (!("str" in item) || !item.str.trim()) continue;
        // The run in PDF space: baseline from (x, y) along (a, b), glyph height along (c, d);
        // split into words by their share of characters, each corner mapped to the view.
        const [a, b, c, d, x, y] = item.transform;
        const along = Math.hypot(a, b) || 1;
        const up = Math.hypot(c, d) || item.height || 1;
        const [ux, uy] = [a / along, b / along];
        const [vx, vy] = [c / up, d / up];
        const length = item.str.length;
        for (const match of item.str.matchAll(/\S+/g)) {
          const from = (item.width * match.index) / length;
          const to = (item.width * (match.index + match[0].length)) / length;
          const corners = [
            [from, -0.2 * up],
            [to, -0.2 * up],
            [from, 0.8 * up],
            [to, 0.8 * up],
          ].map(([s, h]) =>
            viewport.convertToViewportPoint(x + ux * s + vx * h, y + uy * s + vy * h),
          );
          const xs = corners.map((p) => p[0] as number);
          const ys = corners.map((p) => p[1] as number);
          words.push({
            text: match[0],
            box: {
              left: Math.min(...xs),
              top: Math.min(...ys),
              right: Math.max(...xs),
              bottom: Math.max(...ys),
            },
          });
        }
      }
      return words;
    },
    async destroy() {
      if (destroyed) return;
      destroyed = true;
      open -= 1;
      await task.destroy();
    },
  };
}
