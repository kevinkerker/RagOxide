<!-- One excerpt of a page (F-M2): the boxes of the passage with a margin as paper on the
     tray, fitted to the width up to 300 %, the mark over each box and the source number on
     the tray beside it at the height of the box (left for a box in the left half). -->
<script lang="ts">
  import { t, type EvidenceKind } from "$shell";
  import MarginNumber from "./MarginNumber.svelte";
  import PageCanvas from "./PageCanvas.svelte";
  import { size as observeSize } from "./render/size";
  import { canGrow, excerptRect, spacingOf, visibleBox, type Excerpt } from "./model/anchors";
  import type { Size } from "./model/geometry";
  import { cssScaleOf, percentOf } from "./render/scale";
  import type { PageSource } from "./render/source";

  interface Props {
    source: PageSource;
    excerpt: Excerpt;
    size: Size;
    /** `null`: fitted; otherwise percent (F-M2). */
    zoom: number | null;
    number: number | null;
    kind: EvidenceKind | null;
    /** Fallback text for the alternative when no element carries the box (M54). */
    quoted: string | null;
    ondrawn?: () => void;
    onerror?: (error: unknown) => void;
    /** Reports the fitted scale in percent, for "+" and "−". */
    onfit?: (percent: number) => void;
  }

  let { source, excerpt, size, zoom, number, kind, quoted, ondrawn, onerror, onfit }: Props =
    $props();

  let steps = $state(0);
  /** Width for the paper: the scroll box between the gutters (M14: drawn anew on change). */
  let width = $state(0);
  const spacing = $derived(spacingOf(source.kind, size));
  const rect = $derived(excerptRect(excerpt, size, spacing, steps));
  // The paper's 1 px border on both sides stays inside the width.
  const fit = $derived(width > 2 ? (width - 2) / (rect.right - rect.left) : 1);
  const scale = $derived(cssScaleOf(source.kind, fit, zoom));

  $effect(() => {
    if (width > 0) onfit?.(percentOf(source.kind, cssScaleOf(source.kind, fit, null)));
  });
  const found = $derived(kind === "found");
  const text = $derived(
    [...new Set(excerpt.boxes.map((b) => b.text ?? quoted ?? ""))]
      .filter((s) => s !== "")
      .join(" "),
  );
  const middle = $derived(size.width / 2);

  function place(box: { left: number; top: number; right: number; bottom: number }) {
    const shown = visibleBox(box, 4 / scale);
    return {
      left: (shown.left - rect.left) * scale,
      top: (shown.top - rect.top) * scale,
      width: (shown.right - shown.left) * scale,
      height: (shown.bottom - shown.top) * scale,
    };
  }
</script>

<figure class="excerpt" data-jump="">
  {#if excerpt.labels.length > 0}
    <figcaption>
      {excerpt.labels.map((label) => t(`viewer.${label.key}`, label.params)).join(" · ")}
    </figcaption>
  {/if}
  <div class="row">
    <div class="gutter">
      {#if number !== null}
        {#each excerpt.boxes as box, i (i)}
          {#if (box.box.left + box.box.right) / 2 < middle}
            <span class="at" style:top="{place(box.box).top}px"
              ><MarginNumber {number} {kind} /></span
            >
          {/if}
        {/each}
      {/if}
    </div>
    <!-- A zoomed excerpt scrolls with the arrow keys (M53). -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      class="scroll"
      use:observeSize={(w) => (width = w)}
      tabindex={scale * (rect.right - rect.left) > width + 1 ? 0 : undefined}
    >
      <div
        class="paper"
        data-page={excerpt.page}
        data-clip="{rect.left} {rect.top}"
        data-scale={scale}
        style:width="{(rect.right - rect.left) * scale}px"
        style:height="{(rect.bottom - rect.top) * scale}px"
      >
        <div
          class="picture"
          role="img"
          aria-label={t("viewer.excerpt.alt", { page: excerpt.page, text })}
        >
          {#if width > 0}
            <PageCanvas {source} page={excerpt.page} clip={rect} {scale} {ondrawn} {onerror} />
          {/if}
        </div>
        {#each excerpt.boxes as box, i (i)}
          {@const at = place(box.box)}
          {#if box.first}
            <mark
              class="area"
              class:found
              style:left="{at.left}px"
              style:top="{at.top}px"
              style:width="{at.width}px"
              style:height="{at.height}px"
              ><span class="sr-only">{box.text ?? quoted ?? ""}</span></mark
            >
          {:else}
            <span
              class="area"
              class:found
              aria-hidden="true"
              style:left="{at.left}px"
              style:top="{at.top}px"
              style:width="{at.width}px"
              style:height="{at.height}px"
            ></span>
          {/if}
        {/each}
      </div>
    </div>
    <div class="gutter">
      {#if number !== null}
        {#each excerpt.boxes as box, i (i)}
          {#if (box.box.left + box.box.right) / 2 >= middle}
            <span class="at" style:top="{place(box.box).top}px"
              ><MarginNumber {number} {kind} /></span
            >
          {/if}
        {/each}
      {/if}
    </div>
  </div>
  {#if canGrow(rect, size)}
    <button type="button" class="tray" onclick={() => (steps += 1)}
      >{t("viewer.excerpt.context")}</button
    >
  {/if}
</figure>

<style>
  .excerpt {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  figcaption {
    margin-left: calc(var(--target) + var(--space-1));
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    color: var(--color-text-muted);
  }

  .row {
    display: flex;
    gap: var(--space-1);
    align-items: stretch;
  }

  .gutter {
    position: relative;
    flex: none;
    width: var(--target);
  }

  .at {
    position: absolute;
    left: 0;
    right: 0;
    display: flex;
    justify-content: center;
  }

  .scroll {
    flex: 1 1 0;
    min-width: 0;
    overflow-x: auto;
  }

  /* Paper stays light in the dark scheme too (F-M11): light-dark() picks the light half. */
  .paper {
    color-scheme: light;
    position: relative;
    background: var(--color-sheet);
    border: 1px solid var(--color-hairline);
    box-sizing: content-box;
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

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  .tray {
    align-self: flex-start;
    margin-left: calc(var(--target) + var(--space-1));
    min-height: var(--target);
    padding: 0 var(--space-3);
    border: 1px solid var(--color-tray-border);
    border-radius: var(--radius-control);
    background: var(--color-side);
    color: var(--color-text);
    font: inherit;
    cursor: pointer;
  }
</style>
