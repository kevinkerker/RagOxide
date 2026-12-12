// Keyboard and pointer behaviour of the row menu "…" (menu button pattern of the WAI-ARIA
// Authoring Practices): it opens with the focus on the first item, arrows move between
// the items, Home and End go to the ends, Escape closes and returns the focus to the
// button, Tab and a click outside close.

function items(menu: HTMLElement): HTMLElement[] {
  return [...menu.querySelectorAll<HTMLElement>('[role="menuitem"]')];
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
  queueMicrotask(() => items(node)[0]?.focus());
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

/** Opens the menu above its button when there is not enough room below it. */
export function placeMenu(node: HTMLElement) {
  const anchor = node.parentElement?.getBoundingClientRect();
  if (anchor) {
    const below = window.innerHeight - anchor.bottom;
    node.dataset.side = below >= node.offsetHeight || below >= anchor.top ? "below" : "above";
  }
  return {};
}
