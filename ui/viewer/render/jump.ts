// The jump to the passage (M11, M27): only the scroll box of the view moves, never the
// answer column or the page (in the narrow layout the shell scrolls to the evidence).

/** Scrolls the view's own scroll box so that `target` stands at its top. */
export function jumpTo(target: Element | null | undefined): void {
  const root = target?.closest<HTMLElement>("[data-scroll-root]");
  if (!target || !root || root.scrollHeight <= root.clientHeight) return;
  const offset = target.getBoundingClientRect().top - root.getBoundingClientRect().top;
  root.scrollTop += offset;
}

/** The first passage in `within`: the first excerpt or the first marked element. */
export function firstPassage(within: Element | null | undefined): Element | null {
  return within?.querySelector("[data-jump]") ?? null;
}

/** What ends holding the passage: the user scrolls, points, touches or types in the box. */
const USER = ["wheel", "touchstart", "pointerdown", "keydown"] as const;

/**
 * Jumps to the first passage in `root` and keeps it at the top while the layout settles
 * (the page map moves beside the excerpts once the width is measured, pages get their
 * size, notes appear), until the user moves the box or `stop` is called (M11). A scroll
 * that is not the view's own alignment ends it too: a screen reader, the search of the
 * browser or a Tab from outside moved the box. Only a box cut short by the layout is no
 * such scroll.
 */
export function holdPassage(root: HTMLElement): () => void {
  let frame = 0;
  /** Where the last own alignment left the box. */
  let expected = root.scrollTop;
  const align = () => {
    const passage = firstPassage(root);
    if (!passage) return;
    const offset = passage.getBoundingClientRect().top - root.getBoundingClientRect().top;
    if (Math.abs(offset) >= 0.5) root.scrollTop += offset;
    expected = root.scrollTop;
  };
  const scrolled = () => {
    const top = root.scrollTop;
    if (Math.abs(top - expected) <= 1) return;
    if (top < expected && top >= root.scrollHeight - root.clientHeight - 1) {
      expected = top;
      return;
    }
    stop();
  };
  const later = () => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(align);
  };
  const sizes = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(later);
  const observeAll = () => {
    for (const child of root.querySelectorAll(":scope > *, [data-jump]")) sizes?.observe(child);
  };
  const changes =
    typeof MutationObserver === "undefined"
      ? null
      : new MutationObserver(() => {
          observeAll();
          later();
        });
  const stop = () => {
    cancelAnimationFrame(frame);
    sizes?.disconnect();
    changes?.disconnect();
    for (const name of USER) root.removeEventListener(name, stop);
    root.removeEventListener("scroll", scrolled);
  };
  align();
  observeAll();
  changes?.observe(root, { childList: true, subtree: true });
  for (const name of USER) root.addEventListener(name, stop, { passive: true });
  root.addEventListener("scroll", scrolled, { passive: true });
  return stop;
}
