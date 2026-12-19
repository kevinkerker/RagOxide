// Pure rules of the view: anchors and excerpts (M05, M13 F-M2), scale and canvas bands
// (M12, M14), grid (M30, M51), slides (M32), image kind (M22), limits (M45), folders (M40).
import { describe, expect, test } from "vitest";
import type { Anchor, Document } from "$api";
import {
  excerptRect,
  excerptsOf,
  missOf,
  overlaps,
  placeBoxes,
  sameAnchor,
  spacingOf,
  visibleBox,
} from "./model/anchors";
import { folderOf } from "./model/paths";
import { tooLarge, tooManyPixels } from "./model/limits";
import { columnName, gridOf, GRID_COLUMNS, GRID_ROWS } from "./model/sheet";
import { partsOf, slideRows } from "./model/slides";
import { imageKindOf } from "./model/sniff";
import { headingTag } from "./model/text";
import { bandsOf, MAX_CANVAS_PIXELS } from "./render/bands";
import { cssScaleOf, percentOf, zoomIn, zoomOut } from "./render/scale";

const A4 = { width: 595, height: 842 };
const page = (n: number, left: number, top: number, right: number, bottom: number): Anchor => ({
  type: "page",
  page: n,
  bbox: { left, top, right, bottom },
});

describe("anchors (M05, F-M2)", () => {
  test("two slide anchors are the same only with the same slide and part (ADR 0098)", () => {
    const a: Anchor = { type: "slide", slide: 2, in_notes: true };
    expect(sameAnchor(a, { type: "slide", slide: 2, in_notes: true })).toBe(true);
    expect(sameAnchor(a, { type: "slide", slide: 2, in_notes: false })).toBe(false);
  });

  test("boxes overlap by area, touching lines do not", () => {
    expect(overlaps(page(1, 0, 0, 10, 10), page(1, 5, 5, 20, 20))).toBe(true);
    expect(overlaps(page(1, 0, 0, 10, 10), page(1, 0, 10, 10, 20))).toBe(false);
    expect(overlaps(page(1, 0, 0, 10, 10), page(2, 0, 0, 10, 10))).toBe(false);
  });

  test("an anchor of another variant, page or element misses", () => {
    const content = {
      elements: [{ anchors: [], kind: { type: "text" }, text: "a" }],
    } as unknown as Document;
    expect(missOf({ type: "paragraph", element: 0 }, "pdf", content, [A4])).toEqual({
      kind: "variant",
    });
    expect(missOf(page(3, 0, 0, 1, 1), "pdf", content, [A4])).toEqual({ kind: "page", page: 3 });
    expect(missOf({ type: "paragraph", element: 1 }, "docx", content, [])).toEqual({
      kind: "element",
      element: 1,
    });
    expect(missOf(page(1, 10, 10, 20, 20), "pdf", content, [A4])).toBeNull();
  });

  test("boxes over the edge are cut to the page; a box of height 0 still shows (M51)", () => {
    const [placed] = placeBoxes([page(1, -50, -50, 5000, 5000)], null, [A4]);
    expect(placed.box).toEqual({ left: 0, top: 0, right: 595, bottom: 842 });
    const shown = visibleBox({ left: 10, top: 10, right: 10, bottom: 10 }, 4);
    expect(shown.bottom - shown.top).toBe(4);
  });

  test("a column break gives two excerpts: linke Spalte, weiter in der rechten Spalte (M13)", () => {
    const boxes = placeBoxes([page(1, 50, 400, 280, 700), page(1, 320, 80, 550, 300)], null, [A4]);
    const excerpts = excerptsOf(boxes, [A4], "pdf");
    expect(excerpts).toHaveLength(2);
    expect(excerpts[0].labels).toEqual([{ key: "excerpt.leftColumn" }]);
    expect(excerpts[1].labels).toEqual([{ key: "excerpt.rightColumn" }]);
  });

  test("a page break gives weiter auf Seite n; close lines share one excerpt", () => {
    const boxes = placeBoxes(
      [page(1, 50, 700, 500, 720), page(1, 50, 730, 500, 750), page(2, 50, 60, 500, 80)],
      null,
      [A4, A4],
    );
    const excerpts = excerptsOf(boxes, [A4, A4], "pdf");
    expect(excerpts).toHaveLength(2);
    expect(excerpts[1].labels).toEqual([{ key: "excerpt.nextPage", params: { page: 2 } }]);
  });

  test("an excerpt has 12 pt margin; each Mehr Umgebung adds 72 pt (F-M2)", () => {
    const boxes = placeBoxes([page(1, 100, 100, 200, 120)], null, [A4]);
    const [excerpt] = excerptsOf(boxes, [A4], "pdf");
    const spacing = spacingOf("pdf", A4);
    expect(excerptRect(excerpt, A4, spacing, 0)).toEqual({
      left: 88,
      top: 88,
      right: 212,
      bottom: 132,
    });
    expect(excerptRect(excerpt, A4, spacing, 1).left).toBe(16);
  });
});

describe("scale and bands (M12, M14)", () => {
  test("100 % is 96/72 CSS px per point; zoom stops at 300 %, steps of 25", () => {
    expect(percentOf("pdf", 96 / 72)).toBe(100);
    expect(cssScaleOf("pdf", 10, null)).toBeCloseTo(4);
    expect(zoomIn(290)).toBe(300);
    expect(zoomIn(300)).toBeNull();
    expect(zoomIn(110)).toBe(125);
    expect(zoomOut(125, 110)).toBe(null);
    expect(zoomOut(175, 110)).toBe(150);
  });

  test("canvas pixels are at least CSS size × ratio, at most 16 MP per canvas", () => {
    for (const ratio of [1, 1.5]) {
      const clip = { left: 0, top: 0, right: 595, bottom: 842 };
      const css = 4;
      const bands = bandsOf(clip, css, ratio);
      expect(bands[0].width).toBeGreaterThanOrEqual(Math.floor(595 * css * ratio));
      const height = bands.reduce((sum, b) => sum + b.height, 0);
      expect(height).toBeGreaterThanOrEqual(Math.floor(842 * css * ratio));
      for (const band of bands)
        expect(band.width * band.height).toBeLessThanOrEqual(MAX_CANVAS_PIXELS);
    }
    expect(bandsOf({ left: 0, top: 0, right: 595, bottom: 842 }, 4, 1.5).length).toBeGreaterThan(1);
  });
});

describe("grid (M30, M51)", () => {
  const table = (rows: number, cols: number): Document =>
    ({
      format: "xlsx",
      pages: [],
      elements: [
        {
          text: "",
          anchors: [
            {
              type: "sheet",
              sheet: "S",
              range: { start_row: 0, start_col: 0, end_row: rows - 1, end_col: cols - 1 },
            },
          ],
          kind: {
            type: "table",
            cells: Array.from({ length: rows * cols }, (_, i) => ({
              row: Math.floor(i / cols),
              col: i % cols,
              row_span: 1,
              col_span: 1,
              text: `${Math.floor(i / cols)}:${i % cols}`,
              column_header: i < cols,
              row_header: false,
              anchor: null,
            })),
          },
        },
      ],
    }) as unknown as Document;

  test("column names A, Z, AA", () => {
    expect([columnName(0), columnName(25), columnName(26), columnName(27)]).toEqual([
      "A",
      "Z",
      "AA",
      "AB",
    ]);
  });

  test("header rows kept, rows between left out, columns beyond the window named", () => {
    const grid = gridOf(table(100, 20), "S", {
      start_row: 50,
      start_col: 2,
      end_row: 52,
      end_col: 3,
    });
    expect(grid.rows[0]).toMatchObject({ type: "row", row: 0 });
    expect(grid.rows[1]).toEqual({ type: "skip", from: 1, to: 49 });
    expect(grid.columns).toHaveLength(GRID_COLUMNS);
    expect(grid.more).toEqual([{ from: GRID_COLUMNS, to: 19, count: 20 - GRID_COLUMNS }]);
  });

  test("a range of 10,000 rows shows at most GRID_ROWS and says the rest", () => {
    const grid = gridOf(table(10_001, 2), "S", {
      start_row: 1,
      start_col: 0,
      end_row: 10_000,
      end_col: 1,
    });
    expect(grid.rows.filter((r) => r.type === "row").length).toBeLessThanOrEqual(GRID_ROWS + 1);
    expect(grid.rows.at(-1)).toEqual({ type: "skip", from: GRID_ROWS + 1, to: 10_000 });
  });
});

describe("slides, image kind, limits, folders", () => {
  test("slide parts once each; slides between shown ones are left out (M32)", () => {
    const parts = partsOf([
      { type: "slide", slide: 2, in_notes: false },
      { type: "slide", slide: 2, in_notes: true },
      { type: "slide", slide: 2, in_notes: true },
      { type: "slide", slide: 5, in_notes: false },
    ]);
    expect(parts).toHaveLength(3);
    expect(slideRows(parts)).toEqual([
      { type: "slide", slide: 2 },
      { type: "skip", from: 3, to: 4 },
      { type: "slide", slide: 5 },
    ]);
  });

  test("image kind from the first bytes; BigTIFF and unknown bytes are none (M22)", () => {
    const of = (...bytes: number[]) => imageKindOf(new Uint8Array([...bytes, 0, 0, 0, 0]).buffer);
    expect(of(0x89, 0x50, 0x4e, 0x47)).toBe("png");
    expect(of(0xff, 0xd8, 0xff, 0xe0)).toBe("jpeg");
    expect(of(0x49, 0x49, 0x2a, 0x00)).toBe("tiff");
    expect(of(0x4d, 0x4d, 0x00, 0x2a)).toBe("tiff");
    expect(of(0x49, 0x49, 0x2b, 0x00)).toBeNull();
    expect(of(0x25, 0x50, 0x44, 0x46)).toBeNull();
  });

  test("limits of F-M24 at the byte and pixel (M45)", () => {
    expect(tooLarge("pdf", 200_000_000)).toBe(false);
    expect(tooLarge("pdf", 200_000_001)).toBe(true);
    expect(tooLarge("image", 100_000_000)).toBe(false);
    expect(tooLarge("image", 100_000_001)).toBe(true);
    expect(tooLarge("pdf", null)).toBe(false);
    expect(tooManyPixels(20_000, 10_000)).toBe(false);
    expect(tooManyPixels(20_000, 10_001)).toBe(true);
  });

  test("folders compare by whole parts, either separator, any case (M40)", () => {
    expect(folderOf("\\\\NAS\\archiv\\a.pdf", ["\\\\nas\\Archiv"])).toBe("\\\\nas\\Archiv");
    expect(folderOf("\\\\nas\\Archiv2\\a.pdf", ["\\\\nas\\Archiv"])).toBeNull();
    expect(folderOf("C:/Ablage/x.pdf", ["C:\\Ablage"])).toBe("C:\\Ablage");
  });

  test("headings start at h3 below the view's own heading (F-M20)", () => {
    expect([headingTag(1), headingTag(2), headingTag(9)]).toEqual(["h3", "h4", "h6"]);
  });
});

describe("grid of a real workbook (M30)", () => {
  test("the Destatis table shows all nine columns of its range", async () => {
    const { readFileSync } = await import("node:fs");
    const { join } = await import("node:path");
    const content = JSON.parse(
      readFileSync(
        join(
          import.meta.dirname,
          "testdata/parser/de-destatis-grunddaten-krankenhaeuser-2120611257005.xlsx.json",
        ),
        "utf8",
      ),
    ) as Document;
    const anchor = content.elements[6].anchors[0];
    if (anchor.type !== "sheet") throw new Error("sheet anchor expected");
    const grid = gridOf(content, anchor.sheet, anchor.range);
    expect(grid.columns).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8]);
    expect(grid.more).toEqual([]);
  });
});
