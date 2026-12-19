// Images from `document_file` (M21 to M23): PNG and JPEG as they are, TIFF through utif2,
// each page under a `blob:` address that `release` frees again (M46, M49). The format
// comes from the first bytes (F-M17); a page over the pixel limit is not decoded (F-M24).
import type { Page } from "$api";
import type { Size } from "../model/geometry";
import { tooManyPixels } from "../model/limits";
import { imageKindOf } from "../model/sniff";
import type { PageProblem } from "../render/source";

export interface ImagePage {
  /** Pixels after EXIF orientation; `null` if unknown. */
  size: Size | null;
  /** `blob:` address of the picture, `null` with a problem. */
  url: string | null;
  /** The decoded picture to draw from, `null` with a problem. */
  picture: HTMLImageElement | null;
  problem: PageProblem | null;
}

export interface ImageFile {
  pages: ImagePage[];
  release(): void;
}

/** `blob:` addresses this module made and did not free yet, for tests (M46). */
const live = new Set<string>();

export function liveUrls(): string[] {
  return [...live];
}

/** Decodes counted for tests (M45). */
let decodes = 0;

export function decodeCount(): number {
  return decodes;
}

function urlOf(blob: Blob): string {
  const url = URL.createObjectURL(blob);
  live.add(url);
  return url;
}

function free(url: string | null): void {
  if (url && live.delete(url)) URL.revokeObjectURL(url);
}

/** The decoded picture behind `url`; its natural size is after EXIF orientation. */
async function pictureOf(url: string): Promise<HTMLImageElement> {
  const image = new Image();
  image.src = url;
  await image.decode();
  return image;
}

/** A page with its picture, or with the problem and without a `blob:` address. */
async function pageOf(url: string, size: Size | null): Promise<ImagePage> {
  try {
    const picture = await pictureOf(url);
    return {
      size: size ?? { width: picture.naturalWidth, height: picture.naturalHeight },
      url,
      picture,
      problem: null,
    };
  } catch {
    free(url);
    return { size, url: null, picture: null, problem: "decode" };
  }
}

export class UnknownImageError extends Error {
  override name = "UnknownImageError";
}

/**
 * Opens an image file. `pages` are the pages of the ingested content: their size decides
 * whether a page is decoded at all (pixel limit). Throws `UnknownImageError` for bytes that
 * are no PNG, JPEG or TIFF.
 */
export async function openImage(bytes: ArrayBuffer, pages: Page[]): Promise<ImageFile> {
  const kind = imageKindOf(bytes);
  if (!kind) throw new UnknownImageError("unknown image format");
  const over = (index: number, size: Size | null) => {
    const known = pages[index] ?? size;
    return known ? tooManyPixels(known.width, known.height) : false;
  };
  const result: ImagePage[] = [];
  const release = () => result.forEach((page) => free(page.url));
  try {
    if (kind === "tiff") {
      const { readPages, pagePng } = await import("./tiff");
      const { ifds, sizes } = readPages(bytes);
      for (const [i, ifd] of ifds.entries()) {
        if (over(i, sizes[i])) {
          result.push({ size: sizes[i], url: null, picture: null, problem: "pixels" });
          continue;
        }
        let png: Blob;
        try {
          decodes += 1;
          png = await pagePng(bytes, ifd);
        } catch {
          result.push({ size: sizes[i], url: null, picture: null, problem: "decode" });
          continue;
        }
        result.push(await pageOf(urlOf(png), sizes[i]));
      }
    } else if (over(0, null)) {
      result.push({ size: pages[0] ?? null, url: null, picture: null, problem: "pixels" });
    } else {
      decodes += 1;
      const url = urlOf(new Blob([bytes], { type: kind === "png" ? "image/png" : "image/jpeg" }));
      result.push(await pageOf(url, null));
    }
  } catch (error) {
    release();
    throw error;
  }
  return { pages: result, release };
}
