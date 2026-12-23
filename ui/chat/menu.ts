// Keyboard and pointer behaviour of the chat's menus (menu button pattern of the WAI-ARIA
// Authoring Practices): arrows move between the items, Home and End go to the ends,
// Escape closes and returns to the button, Tab closes, a click outside closes.

/** The items of a menu, disabled ones included (they stay focusable and say why). */
function items(menu: HTMLElement): HTMLElement[] {
  return [...menu.querySelectorAll<HTMLElement>('[role^="menuitem"]')];
}

/** Focuses the checked item, else the first. */
export function focusFirst(menu: HTMLElement): void {
  const all = items(menu);
  (all.find((item) => item.getAttribute("aria-checked") === "true") ?? all[0])?.focus();
}

/**
 * Svelte action for a menu: `use:menu={{ close, button }}`. `close(restore)` closes it;
 * with `restore` the focus goes back to the button.
 */
export function menu(
  node: HTMLElement,
  options: { close: (restore: boolean) => void; button: HTMLElement | undefined },
) {
  let current = options;
  const onKey = (event: KeyboardEvent) => {
    const all = items(node);
    const index = all.indexOf(document.activeElement as HTMLElement);
    const move = (to: number) => {
      event.preventDefault();
      all[(to + all.length) % all.length]?.focus();
    };
    if (event.key === "ArrowDown") move(index + 1);
    else if (event.key === "ArrowUp") move(index < 0 ? all.length - 1 : index - 1);
    else if (event.key === "Home") move(0);
    else if (event.key === "End") move(all.length - 1);
    else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      current.close(true);
    } else if (event.key === "Tab") current.close(false);
  };
  const onPointer = (event: PointerEvent) => {
    const target = event.target as Node;
    if (!node.contains(target) && !current.button?.contains(target)) current.close(false);
  };
  node.addEventListener("keydown", onKey);
  document.addEventListener("pointerdown", onPointer, true);
  queueMicrotask(() => focusFirst(node));
  return {
    update(next: typeof options) {
      current = next;
    },
    destroy() {
      node.removeEventListener("keydown", onKey);
      document.removeEventListener("pointerdown", onPointer, true);
    },
  };
}

/** Places a menu as an overlay on the window (`position: fixed`), so no column clips it or
 * scrolls sideways because of it. It is aligned to its parent element: it opens below it,
 * above it when there is more room there, ends at its right edge and moves right just as
 * far as needed to stay 8px inside the window; it is never wider or higher than the window
 * allows and scrolls within itself if needed. Placed again after a change of the window
 * size and when anything scrolls. When its parent is still out of its scrolling column
 * once the layout has settled, the menu closes (`close(false)`) and a focus inside it goes
 * back to `button` without scrolling: no menu floats over other content, and the focus is
 * not lost as it would be with a hidden menu. */
export function placeMenu(
  node: HTMLElement,
  options: { close: (restore: boolean) => void; button: HTMLElement | undefined },
) {
  const margin = 8;
  const gap = 4;
  let frame = 0;
  let current = options;
  let closed = false;
  /** Gives the focus back to the menu when it shows again (see `place`). */
  let refocus: (() => void) | undefined;
  /** `settled`: the second frame after a change, when the columns have their sizes. */
  const place = (settled: boolean) => {
    if (closed) return;
    const anchor = node.parentElement?.getBoundingClientRect();
    if (!anchor) return;
    const area = scrollArea(node)?.getBoundingClientRect();
    const away = area !== undefined && (anchor.bottom <= area.top || anchor.top >= area.bottom);
    // While the layout moves, the parent can be out for a frame: hide only. Hiding drops
    // the focus, so it comes back when the menu shows again.
    if (away && node.contains(document.activeElement)) {
      const item = document.activeElement as HTMLElement;
      refocus = () => item.focus({ preventScroll: true });
    }
    node.style.visibility = away ? "hidden" : "";
    if (away && settled) {
      closed = true;
      current.close(false);
      if (refocus) current.button?.focus({ preventScroll: true });
      return;
    }
    if (!away && refocus) {
      const at = document.activeElement;
      if (at === document.body || at === current.button) refocus();
      refocus = undefined;
    }
    const view = document.documentElement;
    node.style.width = ""; // measure the width from the stylesheet, not from the last placing
    const width = Math.min(node.offsetWidth, view.clientWidth - 2 * margin);
    const below = view.clientHeight - anchor.bottom - gap - margin;
    const above = anchor.top - gap - margin;
    const side = below >= node.scrollHeight || below >= above ? "below" : "above";
    node.dataset.side = side;
    Object.assign(node.style, {
      position: "fixed",
      right: "auto",
      bottom: "auto",
      width: `${width}px`,
      maxHeight: `${Math.max(side === "below" ? below : above, 0)}px`,
      overflowY: "auto",
      left: `${Math.max(margin, Math.min(anchor.right - width, view.clientWidth - margin - width))}px`,
    });
    node.style.top =
      side === "below" ? `${anchor.bottom + gap}px` : `${anchor.top - gap - node.offsetHeight}px`;
  };
  // Two frames: the columns of the frame take their new widths only after the first.
  const later = () => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => {
      place(false);
      frame = requestAnimationFrame(() => place(true));
    });
  };
  place(false);
  // Hidden at the start, the menu cannot take the focus `menu` gives it.
  if (node.style.visibility === "hidden") refocus = () => focusFirst(node);
  window.addEventListener("resize", later);
  window.addEventListener("scroll", later, true);
  return {
    update(next: typeof options) {
      current = next;
    },
    destroy() {
      cancelAnimationFrame(frame);
      window.removeEventListener("resize", later);
      window.removeEventListener("scroll", later, true);
    },
  };
}

function scrollArea(node: HTMLElement): HTMLElement | undefined {
  for (let el = node.parentElement?.parentElement; el; el = el.parentElement) {
    if (/(auto|scroll)/.test(getComputedStyle(el).overflowY)) return el;
  }
  return undefined;
}
