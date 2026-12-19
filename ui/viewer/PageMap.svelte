<!-- Page map (F-M3): each page the passage touches as a small picture of the whole page, the
     boxes of the chosen source filled, those of the other sources of the answer on the
     page only framed. A click opens "Ganze Seite" on that page. -->
<script lang="ts">
  import { t } from "$shell";
  import PageCanvas from "./PageCanvas.svelte";
  import type { Rect, Size } from "./model/geometry";
  import type { PageSource } from "./render/source";

  /** Width of a page picture in CSS pixels at most (F-M3). */
  const MAP_WIDTH = 120;

  interface Props {
    source: PageSource;
    pages: number[];
    /** Boxes of the chosen source and of the other sources, by page. */
    boxes: { page: number; box: Rect; own: boolean }[];
    /** Draw the pictures (after the first excerpt, so that it comes first). */
    draw: boolean;
    /** Beside the excerpts: the pages one below the other. */
    vertical: boolean;
    onopen: (page: number) => void;
  }

  let { source, pages, boxes, draw, vertical, onopen }: Props = $props();

  function scaleOf(size: Size): number {
    return MAP_WIDTH / size.width;
  }
</script>

<nav class="map" class:vertical aria-label={t("viewer.map.label")}>
  {#each pages as page (page)}
    {@const size = source.sizes[page - 1]}
    {#if size}
      {@const scale = scaleOf(size)}
      <button type="button" class="page" onclick={() => onopen(page)}>
        <span
          class="paper"
          style:width="{size.width * scale}px"
          style:height="{size.height * scale}px"
        >
          {#if draw && !source.problem(page)}
            <PageCanvas
              {source}
              {page}
              clip={{ left: 0, top: 0, right: size.width, bottom: size.height }}
              {scale}
            />
          {/if}
          {#each boxes.filter((b) => b.page === page) as box, i (i)}
            <span
              class="box"
              class:own={box.own}
              style:left="{box.box.left * scale}px"
              style:top="{box.box.top * scale}px"
              style:width="{Math.max(2, (box.box.right - box.box.left) * scale)}px"
              style:height="{Math.max(2, (box.box.bottom - box.box.top) * scale)}px"
            ></span>
          {/each}
        </span>
        <span class="label">{t("viewer.map.page", { page, total: source.count })}</span>
      </button>
    {/if}
  {/each}
</nav>

<style>
  .map {
    display: flex;
    gap: var(--space-2);
    flex-wrap: wrap;
    align-content: flex-start;
  }

  .vertical {
    flex: none;
    flex-direction: column;
    flex-wrap: nowrap;
  }

  .page {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-1);
    min-width: var(--target);
    min-height: var(--target);
    padding: var(--space-1);
    border: 1px solid var(--color-tray-border);
    border-radius: var(--radius-control);
    background: var(--color-side);
    color: var(--color-text);
    font: inherit;
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    cursor: pointer;
  }

  .paper {
    color-scheme: light;
    position: relative;
    display: block;
    background: var(--color-sheet);
    border: 1px solid var(--color-hairline);
    overflow: hidden;
  }

  .box {
    position: absolute;
    box-sizing: border-box;
    border: 1px solid var(--color-ink-frame);
  }

  .box.own {
    background: var(--color-highlight);
    mix-blend-mode: multiply;
  }

  .label {
    white-space: nowrap;
  }
</style>
