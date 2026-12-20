// What the anchors of a target point at, per format (ADR 0010, M05, F-M23): which anchors
// fit the document, which point into the void, and how page boxes become excerpts (F-M2).
import type { Anchor, Document, DocumentFormat } from "$api";
import { clampTo, inflate, union, type Rect, type Size } from "./geometry";

/** The anchor variant each format carries (ADR 0010). */
export const ANCHOR_TYPE: Record<DocumentFormat, Anchor["type"]> = {
  pdf: "page",
  image: "page",
  docx: "paragraph",
  html: "paragraph",
  markdown: "paragraph",
  xlsx: "sheet",
  xlsb: "sheet",
  pptx: "slide",
};

/** Why an anchor shows nothing; `null` if it fits. */
export type Miss =
  | { kind: "variant" }
  | { kind: "page"; page: number }
  | { kind: "element"; element: number }
  | { kind: "sheet"; sheet: string }
  | { kind: "slide"; slide: number };

/** The sheets of a workbook in order of first appearance. */
export function sheetsOf(content: Document): string[] {
  const names: string[] = [];
  for (const element of content.elements) {
    for (const anchor of element.anchors) {
      if (anchor.type === "sheet" && !names.includes(anchor.sheet)) names.push(anchor.sheet);
    }
  }
  return names;
}

/** The number of slides: the highest slide any element names. */
export function slideCount(content: Document): number {
  let count = 0;
  for (const element of content.elements) {
    for (const anchor of element.anchors) {
      if (anchor.type === "slide") count = Math.max(count, anchor.slide);
    }
  }
  return count;
}

/**
 * Whether `anchor` points at something in `content` (M05, F-M23). `pages` are the pages
 * the bytes have (case (a) of an outdated passage) or, without bytes, those of the content.
 */
export function missOf(
  anchor: Anchor,
  format: DocumentFormat,
  content: Document,
  pages: (Size | null)[],
): Miss | null {
  if (anchor.type !== ANCHOR_TYPE[format]) return { kind: "variant" };
  switch (anchor.type) {
    case "page": {
      const size = pages[anchor.page - 1];
      if (!Number.isInteger(anchor.page) || !size) return { kind: "page", page: anchor.page };
      return clampTo(anchor.bbox, size) ? null : { kind: "page", page: anchor.page };
    }
    case "paragraph":
      return Number.isInteger(anchor.element) &&
        anchor.element >= 0 &&
        anchor.element < content.elements.length
        ? null
        : { kind: "element", element: anchor.element };
    case "sheet":
      return sheetsOf(content).includes(anchor.sheet)
        ? null
        : { kind: "sheet", sheet: anchor.sheet };
    case "slide":
      return anchor.slide >= 1 && anchor.slide <= slideCount(content)
        ? null
        : { kind: "slide", slide: anchor.slide };
  }
}

/** Two anchors name the same place: same page and box, same slide and part, ... (ADR 0098). */
export function sameAnchor(a: Anchor, b: Anchor): boolean {
  if (a.type === "page" && b.type === "page") {
    const close = (x: number, y: number) => Math.abs(x - y) < 0.5;
    return (
      a.page === b.page &&
      close(a.bbox.left, b.bbox.left) &&
      close(a.bbox.top, b.bbox.top) &&
      close(a.bbox.right, b.bbox.right) &&
      close(a.bbox.bottom, b.bbox.bottom)
    );
  }
  if (a.type === "slide" && b.type === "slide")
    return a.slide === b.slide && a.in_notes === b.in_notes;
  if (a.type === "sheet" && b.type === "sheet") return a.sheet === b.sheet;
  if (a.type === "paragraph" && b.type === "paragraph") return a.element === b.element;
  return false;
}

/**
 * Whether two anchors overlap: boxes sharing area (touching is not enough, neighbouring
 * lines touch), or the same box; ranges sharing a cell; the same element or slide part.
 */
export function overlaps(a: Anchor, b: Anchor): boolean {
  if (a.type === "page" && b.type === "page") {
    return (
      sameAnchor(a, b) ||
      (a.page === b.page &&
        a.bbox.left < b.bbox.right &&
        b.bbox.left < a.bbox.right &&
        a.bbox.top < b.bbox.bottom &&
        b.bbox.top < a.bbox.bottom)
    );
  }
  if (a.type === "sheet" && b.type === "sheet") {
    return (
      a.sheet === b.sheet &&
      a.range.start_row <= b.range.end_row &&
      b.range.start_row <= a.range.end_row &&
      a.range.start_col <= b.range.end_col &&
      b.range.start_col <= a.range.end_col
    );
  }
  return sameAnchor(a, b);
}

// ------------------------------------------------------------------ excerpts (F-M2)

/** A box of the target on a page, with the passage (element) it belongs to. */
export interface PlacedBox {
  page: number;
  box: Rect;
  /** Index of the anchor in the target. */
  anchor: number;
  /** Same number for the boxes of one element (a paragraph over a page or column break). */
  passage: number;
  /** The first box of its passage: the `mark` element; later ones continue it. */
  first: boolean;
  /** Text of the passage: the element's text, or `null` if no element has this box. */
  text: string | null;
}

/** Margin, merge distance and step of "Mehr Umgebung" in page units (F-M2). */
export interface Spacing {
  margin: number;
  gap: number;
  step: number;
}

export function spacingOf(kind: "pdf" | "image", page: Size): Spacing {
  if (kind === "pdf") return { margin: 12, gap: 24, step: 72 };
  const short = Math.min(page.width, page.height);
  // Images have no points; the margin is 1 % of the shorter edge (F-M2) and one step of
  // "Mehr Umgebung" six times that, as 72 pt are six times the 12 pt of a PDF.
  return { margin: short * 0.01, gap: page.height * 0.02, step: short * 0.06 };
}

/**
 * The page boxes of the target that lie on a page, each tied to its passage: the element
 * of `content` that carries the same box, else a passage of its own.
 */
export function placeBoxes(
  anchors: Anchor[],
  content: Document | null,
  pages: (Size | null)[],
): PlacedBox[] {
  const placed: PlacedBox[] = [];
  const seen = new Set<number>();
  anchors.forEach((anchor, index) => {
    if (anchor.type !== "page") return;
    const size = pages[anchor.page - 1];
    const box = size ? clampTo(anchor.bbox, size) : null;
    if (!box) return;
    const element =
      content?.elements.findIndex((e) => e.anchors.some((a) => sameAnchor(a, anchor))) ?? -1;
    const passage = element >= 0 ? element : -1 - index;
    placed.push({
      page: anchor.page,
      box,
      anchor: index,
      passage,
      first: !seen.has(passage),
      text: element >= 0 ? content!.elements[element].text : null,
    });
    seen.add(passage);
  });
  return placed;
}

export interface Excerpt {
  page: number;
  /** Boxes in this excerpt, in anchor order. */
  boxes: PlacedBox[];
  /** The boxes' union, before the margin. */
  core: Rect;
  /** Labels: "linke Spalte", "Teil 1 von 3", "weiter auf Seite 2" (keys and values). */
  labels: { key: string; params?: Record<string, number> }[];
}

/**
 * Groups the boxes into excerpts (F-M2): boxes of one page that overlap across and lie at
 * most the merge distance apart share one; the excerpts keep the order of the anchors.
 */
export function excerptsOf(
  boxes: PlacedBox[],
  pages: (Size | null)[],
  kind: "pdf" | "image",
): Excerpt[] {
  const gapOf = (page: number) => {
    const size = pages[page - 1];
    return size ? spacingOf(kind, size).gap : 0;
  };
  const groups: PlacedBox[][] = [];
  const close = (a: PlacedBox, b: PlacedBox) =>
    a.page === b.page &&
    a.box.left <= b.box.right &&
    b.box.left <= a.box.right &&
    Math.max(a.box.top, b.box.top) - Math.min(a.box.bottom, b.box.bottom) <= gapOf(a.page);
  for (const box of boxes) {
    const joined = groups.filter((g) => g.some((other) => close(other, box)));
    if (joined.length === 0) {
      groups.push([box]);
      continue;
    }
    // A box can link two groups; they become one at the place of the earlier.
    const [keep, ...rest] = joined;
    keep.push(box, ...rest.flat());
    for (const group of rest) groups.splice(groups.indexOf(group), 1);
    keep.sort((a, b) => a.anchor - b.anchor);
  }
  const excerpts: Excerpt[] = groups.map((group) => ({
    page: group[0].page,
    boxes: group,
    core: union(group.map((b) => b.box)),
    labels: [],
  }));
  label(excerpts, (page) => pages[page - 1]?.width ?? Number.POSITIVE_INFINITY);
  return excerpts;
}

/** "weiter auf Seite n", "linke Spalte" and "weiter in der rechten Spalte", "Teil n von m". */
function label(excerpts: Excerpt[], widthOf: (page: number) => number): void {
  excerpts.forEach((excerpt, i) => {
    if (i > 0 && excerpts[i - 1].page !== excerpt.page) {
      excerpt.labels.push({ key: "excerpt.nextPage", params: { page: excerpt.page } });
    }
  });
  const byPage = new Map<number, Excerpt[]>();
  for (const excerpt of excerpts)
    byPage.set(excerpt.page, [...(byPage.get(excerpt.page) ?? []), excerpt]);
  for (const [page, onPage] of byPage) {
    if (onPage.length < 2) continue;
    const [a, b] = onPage;
    const middle = widthOf(page) / 2;
    if (onPage.length === 2 && a.core.right <= middle && b.core.left >= middle) {
      a.labels.push({ key: "excerpt.leftColumn" });
      b.labels.push({ key: "excerpt.rightColumn" });
    } else {
      onPage.forEach((excerpt, i) =>
        excerpt.labels.push({
          key: "excerpt.part",
          params: { current: i + 1, total: onPage.length },
        }),
      );
    }
  }
}

/** The rectangle an excerpt shows: its boxes, the margin and `steps` of more context. */
export function excerptRect(excerpt: Excerpt, page: Size, spacing: Spacing, steps: number): Rect {
  const grown = inflate(excerpt.core, spacing.margin + steps * spacing.step);
  return clampTo(grown, page) ?? { left: 0, top: 0, right: page.width, bottom: page.height };
}

/** Whether "Mehr Umgebung" can still grow the excerpt. */
export function canGrow(rect: Rect, page: Size): boolean {
  return rect.left > 0 || rect.top > 0 || rect.right < page.width || rect.bottom < page.height;
}

/** Height of a box at least `min` units, so a box of height 0 still shows (M51). */
export function visibleBox(box: Rect, min: number): Rect {
  const grow = (from: number, to: number) =>
    to - from >= min ? [from, to] : [from - min / 2, to + min / 2];
  const [left, right] = grow(box.left, box.right);
  const [top, bottom] = grow(box.top, box.bottom);
  return { left, top, right, bottom };
}
