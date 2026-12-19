// The text excerpt of DOCX, HTML and Markdown and the reading version of every format
// (F-M5, F-M12): which elements show, how list items group, the headings around the cut.
import type { Anchor, Document, Element } from "$api";
import { overlaps } from "./anchors";

/** Elements that show as one block: a single element or a run of list items. */
export type Block = { type: "element"; index: number } | { type: "list"; items: number[] };

/** Header and footer lines show only when an anchor points at them (F-M5). */
export function shown(element: Element, index: number, marked: ReadonlySet<number>): boolean {
  return element.kind.type !== "furniture" || marked.has(index);
}

/** `indices` in order as blocks; neighbouring list items form one list (F-M20: role list). */
export function blocksOf(indices: number[], elements: Element[]): Block[] {
  const blocks: Block[] = [];
  for (const index of indices) {
    const last = blocks.at(-1);
    if (elements[index].kind.type === "list_item") {
      if (last?.type === "list" && last.items.at(-1) === index - 1) last.items.push(index);
      else blocks.push({ type: "list", items: [index] });
    } else {
      blocks.push({ type: "element", index });
    }
  }
  return blocks;
}

/** The elements a text excerpt shows: first to last marked one, one shown element around. */
export function excerptIndices(elements: Element[], marked: ReadonlySet<number>): number[] {
  const visible = elements.map((_, i) => i).filter((i) => shown(elements[i], i, marked));
  const hits = visible.filter((i) => marked.has(i));
  if (hits.length === 0) return [];
  const first = visible.indexOf(hits[0]);
  const last = visible.indexOf(hits.at(-1)!);
  return visible.slice(Math.max(0, first - 1), last + 2);
}

/** Text of the nearest heading before `index`, `null` at the start. */
export function headingBefore(elements: Element[], index: number): string | null {
  for (let i = index - 1; i >= 0; i--) {
    if (elements[i].kind.type === "heading") return elements[i].text;
  }
  return null;
}

/** Text of the next heading after `index`, `null` at the end. */
export function headingAfter(elements: Element[], index: number): string | null {
  for (let i = index + 1; i < elements.length; i++) {
    if (elements[i].kind.type === "heading") return elements[i].text;
  }
  return null;
}

/** Heading level in the view: level 1 of the document is `h3`, `h2` stays free (F-M20). */
export function headingTag(level: number): "h3" | "h4" | "h5" | "h6" {
  const n = Math.min(6, Math.max(3, Math.round(level) + 2));
  return `h${n}` as "h3" | "h4" | "h5" | "h6";
}

/** Elements of the reading version marked by the target: their anchors overlap (F-M12). */
export function overlapping(content: Document, anchors: Anchor[]): Set<number> {
  const marked = new Set<number>();
  content.elements.forEach((element, i) => {
    if (element.anchors.some((a) => anchors.some((b) => overlaps(a, b)))) marked.add(i);
  });
  return marked;
}

/** The page an element starts on, for the reading version of PDF and image; `null` if none. */
export function pageOf(element: Element): number | null {
  const anchor = element.anchors.find((a) => a.type === "page");
  return anchor?.type === "page" ? anchor.page : null;
}
