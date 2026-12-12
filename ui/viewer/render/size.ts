// Size of an element for the scale of excerpts and pages (M14). The new size is applied in
// the next frame, not inside the observer: a layout change caused by it would otherwise end
// the observer's round with an error ("ResizeObserver loop", M52).

/** Svelte action: calls `report` with the content box size whenever it changes. */
export function size(node: HTMLElement, report: (width: number, height: number) => void) {
  let current = report;
  let frame = 0;
  if (typeof ResizeObserver === "undefined") return {};
  const observer = new ResizeObserver(() => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => current(node.clientWidth, node.clientHeight));
  });
  observer.observe(node);
  return {
    update(next: (width: number, height: number) => void) {
      current = next;
    },
    destroy() {
      cancelAnimationFrame(frame);
      observer.disconnect();
    },
  };
}
