// Slides as text (F-M7): the elements of each slide and of its notes, the slides a target
// names in the order of its anchors, slides in between left out.
import type { Anchor, Document } from "$api";
import { slideCount } from "./anchors";

export interface Slide {
  slide: number;
  /** Indices of the elements on the slide and in its notes. */
  body: number[];
  notes: number[];
}

/** Every slide from 1 to the highest named, with its elements. */
export function slidesOf(content: Document): Slide[] {
  const slides: Slide[] = Array.from({ length: slideCount(content) }, (_, i) => ({
    slide: i + 1,
    body: [],
    notes: [],
  }));
  content.elements.forEach((element, index) => {
    const anchor = element.anchors.find((a) => a.type === "slide");
    if (anchor?.type !== "slide") return;
    const slide = slides[anchor.slide - 1];
    if (slide) (anchor.in_notes ? slide.notes : slide.body).push(index);
  });
  return slides;
}

/** One slide part a target names: the slide or its notes (ADR 0098). */
export interface SlidePart {
  slide: number;
  inNotes: boolean;
}

/** The slide parts of `anchors` in their order, each once. */
export function partsOf(anchors: Anchor[]): SlidePart[] {
  const parts: SlidePart[] = [];
  for (const anchor of anchors) {
    if (anchor.type !== "slide") continue;
    if (!parts.some((p) => p.slide === anchor.slide && p.inNotes === anchor.in_notes)) {
      parts.push({ slide: anchor.slide, inNotes: anchor.in_notes });
    }
  }
  return parts;
}

/** A slide to show or a line for slides left out between two shown ones. */
export type SlideRow =
  { type: "slide"; slide: number } | { type: "skip"; from: number; to: number };

/** The slides of the parts in order of first naming, with the slides in between left out. */
export function slideRows(parts: SlidePart[]): SlideRow[] {
  const order: number[] = [];
  for (const part of parts) if (!order.includes(part.slide)) order.push(part.slide);
  const rows: SlideRow[] = [];
  order.forEach((slide, i) => {
    const previous = order[i - 1];
    if (previous !== undefined && slide > previous + 1) {
      rows.push({ type: "skip", from: previous + 1, to: slide - 1 });
    }
    rows.push({ type: "slide", slide });
  });
  return rows;
}
