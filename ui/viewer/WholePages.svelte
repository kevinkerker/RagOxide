<!-- "Ganze Seite" (F-M4, F-M25): the pages as a sequence in their own scrolling box, at
     most as high as the window, with page width, whole page and 50 to 200 %, a field for the
     page number and the fixed button "Zur Stelle". Only visible pages and one on each side
     are drawn. -->
<script lang="ts">
  import type { Document } from "$api";
  import { t, type EvidenceKind } from "$shell";
  import { tick } from "svelte";
  import Elements from "./Elements.svelte";
  import MarginNumber from "./MarginNumber.svelte";
  import PageCanvas from "./PageCanvas.svelte";
  import { size } from "./render/size";
  import { visibleBox, type PlacedBox } from "./model/anchors";
  import type { Size } from "./model/geometry";
  import { pageOf } from "./model/text";
  import { PAGE_ZOOMS, unitOf } from "./render/scale";
  import type { PageSource } from "./render/source";

  interface Props {
    source: PageSource;
    content: Document;
    boxes: PlacedBox[];
    number: number | null;
    kind: EvidenceKind | null;
    quoted: string | null;
    /** Page to open on; on the page of the passage the view opens at its first box. */
    start: number;
    /** Back to the excerpts; `null` without excerpts. */
    onexcerpt: (() => void) | null;
  }

  let { source, content, boxes, number, kind, quoted, start, onexcerpt }: Props = $props();

  type Zoom = "width" | "page" | (typeof PAGE_ZOOMS)[number];
  let zoom = $state<Zoom>("width");
  let box = $state<HTMLElement>();
  let width = $state(0);
  let height = $state(0);
  let visible = $state<number[]>([]);
  let current = $state(1);
  let typed = $state<string | null>(null);
  let invalid = $state<string | null>(null);
  let passageOut = $state(false);
  const id = $props.id();
  const found = $derived(kind === "found");

  // A page without a size (damaged) takes the ingested size or that of another page; with
  // none at all, A4 in points.
  const fallback = $derived(source.sizes.find((s) => s !== null) ?? { width: 595, height: 842 });
  const sizes = $derived(
    Array.from({ length: source.count }, (_, i) => source.sizes[i] ?? content.pages[i] ?? fallback),
  );
  const unit = $derived(unitOf(source.kind));

  function scaleOf(size: Size): number {
    const fitWidth = width > 2 ? (width - 2) / size.width : unit;
    if (zoom === "width") return fitWidth;
    if (zoom === "page")
      return Math.min(fitWidth, height > 2 ? (height - 2) / size.height : fitWidth);
    return (zoom / 100) * unit;
  }

  const drawn = $derived.by(() => {
    if (visible.length === 0) return new Set<number>();
    const low = Math.max(1, Math.min(...visible) - 1);
    const high = Math.min(source.count, Math.max(...visible) + 1);
    return new Set(Array.from({ length: high - low + 1 }, (_, i) => low + i));
  });

  /** Text of the elements on a page whose picture cannot be drawn (M19). */
  function elementsOn(page: number): number[] {
    return content.elements.flatMap((element, i) => (pageOf(element) === page ? [i] : []));
  }

  function observePage(node: HTMLElement, page: number) {
    if (typeof IntersectionObserver === "undefined" || !box) return;
    const observer = new IntersectionObserver(
      ([entry]) => {
        const others = visible.filter((p) => p !== page);
        visible = entry.isIntersecting ? [...others, page].sort((a, b) => a - b) : others;
        if (visible.length > 0) current = visible[0];
      },
      { root: box },
    );
    observer.observe(node);
    return { destroy: () => observer.disconnect() };
  }

  function observePassage(node: HTMLElement, active: boolean) {
    if (!active || typeof IntersectionObserver === "undefined" || !box) return;
    const observer = new IntersectionObserver(([entry]) => (passageOut = !entry.isIntersecting), {
      root: box,
    });
    observer.observe(node);
    return { destroy: () => observer.disconnect() };
  }

  function scrollTo(target: Element | null | undefined) {
    if (!box || !target) return;
    const outer = box.getBoundingClientRect();
    const inner = target.getBoundingClientRect();
    box.scrollTop += inner.top - outer.top - 8;
    box.scrollLeft += inner.left - outer.left - 8;
  }

  function toPage(page: number) {
    scrollTo(box?.querySelector(`[data-whole-page="${page}"]`));
  }

  function toPassage() {
    scrollTo(box?.querySelector("[data-passage]"));
  }

  function enter() {
    if (typed === null) return;
    const value = typed.trim();
    const page = /^\d+$/.test(value) ? Number(value) : NaN;
    if (Number.isInteger(page) && page >= 1 && page <= source.count) {
      invalid = null;
      typed = null;
      toPage(page);
    } else {
      invalid = value;
    }
  }

  // Open once the box has its size: at the passage when it starts on the start page ("Ganze
  // Seite"), otherwise at the start page (a page clicked in the page map, F-M3).
  let opened = false;
  $effect(() => {
    if (opened || width === 0) return;
    opened = true;
    const atPassage = boxes.length > 0 && boxes[0].page === start;
    void tick().then(() => (atPassage ? toPassage() : toPage(start)));
  });

  function zoomTo(event: Event) {
    const value = (event.currentTarget as HTMLSelectElement).value;
    zoom = value === "width" || value === "page" ? value : (Number(value) as Zoom);
    void tick().then(() => toPage(current));
  }
</script>

<div class="whole">
  <div class="tools">
    {#if onexcerpt}
      <button type="button" class="tray" onclick={onexcerpt}>{t("viewer.actions.excerpt")}</button>
    {/if}
    <label class="field">
      <span>{t("viewer.pages.zoom")}</span>
      <select value={String(zoom)} onchange={zoomTo}>
        <option value="width">{t("viewer.pages.pageWidth")}</option>
        <option value="page">{t("viewer.pages.wholePage")}</option>
        {#each PAGE_ZOOMS as percent (percent)}
          <option value={String(percent)}>{t("viewer.pages.percent", { percent })}</option>
        {/each}
      </select>
    </label>
    <label class="field">
      <span>{t("viewer.pages.pageNumber")}</span>
      <input
        type="text"
        inputmode="numeric"
        size="4"
        value={typed ?? String(current)}
        aria-invalid={invalid !== null}
        aria-describedby="{id}-count{invalid !== null ? ` ${id}-invalid` : ''}"
        oninput={(event) => (typed = event.currentTarget.value)}
        onkeydown={(event) => {
          if (event.key === "Enter") enter();
        }}
        onchange={enter}
      />
      <span id="{id}-count">{t("viewer.pages.pageCount", { total: source.count })}</span>
    </label>
    {#if boxes.length > 0}
      <button type="button" class="tray" class:filled={passageOut} onclick={toPassage}
        >{t("viewer.pages.toPassage")}</button
      >
    {/if}
  </div>
  {#if invalid !== null}
    <p class="invalid" id="{id}-invalid">
      {t("viewer.pages.pageInvalid", { value: invalid, total: source.count })}
    </p>
  {/if}
  <!-- The box scrolls with the arrow keys (M53). -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div
    class="box"
    bind:this={box}
    use:size={(_, h) => (height = h)}
    tabindex="0"
    role="region"
    aria-label={t("viewer.pages.region")}
  >
    <div class="inner" use:size={(w) => (width = w)}>
      {#if width > 0}
        {#each sizes as size, i (i)}
          {@const page = i + 1}
          {@const scale = scaleOf(size)}
          {@const problem = source.problem(page)}
          <div
            class="page"
            class:problem={problem !== null}
            data-whole-page={page}
            data-page={page}
            data-clip="0 0"
            data-scale={scale}
            style:width="{size.width * scale}px"
            style:height={problem === null ? `${size.height * scale}px` : null}
            use:observePage={page}
          >
            {#if problem !== null}
              <p class="sentence">{t("viewer.render.page")}</p>
              <Elements
                elements={content.elements}
                indices={elementsOn(page)}
                marked={new Set(
                  boxes.filter((b) => b.page === page && b.passage >= 0).map((b) => b.passage),
                )}
                {number}
                {kind}
              />
            {:else}
              {#if drawn.has(page)}
                <PageCanvas
                  {source}
                  {page}
                  clip={{ left: 0, top: 0, right: size.width, bottom: size.height }}
                  {scale}
                />
              {/if}
              {#each boxes.filter((b) => b.page === page) as placed, j (j)}
                {@const shown = visibleBox(placed.box, 4 / scale)}
                {@const left = shown.left * scale}
                {@const top = shown.top * scale}
                {#if placed.first}
                  <mark
                    class="area"
                    class:found
                    data-passage={placed === boxes[0] ? "" : undefined}
                    use:observePassage={placed === boxes[0]}
                    style:left="{left}px"
                    style:top="{top}px"
                    style:width="{(shown.right - shown.left) * scale}px"
                    style:height="{(shown.bottom - shown.top) * scale}px"
                    ><span class="sr-only">{placed.text ?? quoted ?? ""}</span></mark
                  >
                {:else}
                  <span
                    class="area"
                    class:found
                    aria-hidden="true"
                    data-passage={placed === boxes[0] ? "" : undefined}
                    style:left="{left}px"
                    style:top="{top}px"
                    style:width="{(shown.right - shown.left) * scale}px"
                    style:height="{(shown.bottom - shown.top) * scale}px"
                  ></span>
                {/if}
                {#if number !== null}
                  {@const leftSide = (placed.box.left + placed.box.right) / 2 < size.width / 2}
                  <span
                    class="number"
                    class:left={leftSide}
                    style:top="{top}px"
                    style:left="{leftSide ? left : shown.right * scale}px"
                    ><MarginNumber {number} {kind} /></span
                  >
                {/if}
              {/each}
            {/if}
          </div>
        {/each}
      {/if}
    </div>
  </div>
</div>

<style>
  .whole {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  .tools {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .field {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    color: var(--color-text);
  }

  select,
  input {
    min-height: var(--target);
    padding: 0 var(--space-2);
    border: 1px solid var(--color-field-on-side);
    border-radius: var(--radius-control);
    background: var(--color-sheet);
    color: var(--color-text);
    font: inherit;
  }

  /* WebKit (WKWebView on macOS) ignores min-height on a native select; the fixed height
     keeps the target of 44 px there. */
  select {
    height: var(--target);
  }

  input {
    width: 5ch;
    min-width: var(--target);
  }

  input[aria-invalid="true"] {
    border-color: var(--color-danger-text);
  }

  .invalid {
    margin: 0;
    color: var(--color-danger-text);
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
  }

  .tray {
    min-height: var(--target);
    min-width: var(--target);
    padding: 0 var(--space-3);
    border: 1px solid var(--color-tray-border);
    border-radius: var(--radius-control);
    background: var(--color-side);
    color: var(--color-text);
    font: inherit;
    cursor: pointer;
  }

  .tray.filled {
    background: var(--color-accent);
    border-color: var(--color-accent-text);
    color: var(--color-on-accent);
  }

  /* Own scroll box, at most as high as the window (F-M25), in the wide layout as high as
     the view (--view-height from Viewer.svelte). */
  .box {
    max-height: min(100dvh, var(--view-height, 100dvh));
    min-height: var(--document-min);
    overflow: auto;
    scrollbar-gutter: stable;
    background: var(--color-side);
    border: 1px solid var(--color-hairline);
    border-radius: var(--radius-control);
  }

  .inner {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) 0;
  }

  .page {
    color-scheme: light;
    position: relative;
    flex: none;
    background: var(--color-sheet);
    border: 1px solid var(--color-hairline);
    box-sizing: content-box;
  }

  .page.problem {
    padding: var(--space-3);
    box-sizing: border-box;
    color: var(--color-text);
  }

  .sentence {
    margin: 0 0 var(--space-2);
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
  }

  .area {
    position: absolute;
    box-sizing: border-box;
    background: var(--color-highlight);
    mix-blend-mode: multiply;
    border: var(--line-strong) solid var(--color-ink-frame);
    border-radius: var(--radius-mark);
    padding: 0;
  }

  .area.found {
    background: transparent;
    mix-blend-mode: normal;
    border-style: dashed;
  }

  /* In the nearer page margin, beside the box (F-M2). */
  .number {
    position: absolute;
    margin-left: var(--space-1);
  }

  .number.left {
    margin-left: 0;
    transform: translateX(calc(-100% - var(--space-1)));
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
