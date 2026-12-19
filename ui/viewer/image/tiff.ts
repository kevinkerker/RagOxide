// TIFF with utif2 (ADR 0220): Chromium does not show TIFF. Loaded through `image/load.ts`
// when the first TIFF is shown (F-M16). Each page becomes a PNG under a `blob:` address.
import * as UTIF from "utif2";

/** Decoded pages counted for tests (M45: a page over the pixel limit is not decoded). */
export let decodedPages = 0;

export interface TiffPage {
  width: number;
  height: number;
}

/** The pages of a TIFF and their sizes, without decoding pixels. */
export function readPages(bytes: ArrayBuffer): { ifds: UTIF.IFD[]; sizes: (TiffPage | null)[] } {
  const ifds = UTIF.decode(bytes);
  const sizes = ifds.map((ifd) => {
    const width = Number((ifd.t256 as number[] | undefined)?.[0]);
    const height = Number((ifd.t257 as number[] | undefined)?.[0]);
    return width > 0 && height > 0 ? { width, height } : null;
  });
  return { ifds, sizes };
}

/** Decodes one page to a PNG blob; throws if the page cannot be decoded. */
export async function pagePng(bytes: ArrayBuffer, ifd: UTIF.IFD): Promise<Blob> {
  decodedPages += 1;
  UTIF.decodeImage(bytes, ifd);
  const rgba = UTIF.toRGBA8(ifd);
  const { width, height } = ifd;
  if (!(width > 0 && height > 0) || rgba.length !== width * height * 4) {
    throw new Error("the TIFF page has no readable image");
  }
  const canvas = new OffscreenCanvas(width, height);
  const context = canvas.getContext("2d");
  if (!context) throw new Error("no 2D canvas");
  context.putImageData(
    new ImageData(
      new Uint8ClampedArray(rgba.buffer as ArrayBuffer, rgba.byteOffset, rgba.length),
      width,
      height,
    ),
    0,
    0,
  );
  return canvas.convertToBlob({ type: "image/png" });
}
