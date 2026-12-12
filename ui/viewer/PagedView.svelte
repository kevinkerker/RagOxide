<!-- PDF and image with a passage (F-M2 to F-M4): page map and excerpts in the order of the
     anchors, "+" and "−", "Weitere Teile", "Ganze Seite". From 440 px width the map stands
     left of the excerpts, below that as a row above them (F-M3, F-M25). -->
<script lang="ts">
  import type { Document } from "$api";
  import { Icon, t, type EvidenceKind } from "$shell";
  import Excerpt from "./Excerpt.svelte";
  import PageMap from "./PageMap.svelte";
  import WholePages from "./WholePages.svelte";
  import { size } from "./render/size";
  import { excerptsOf, type PlacedBox } from "./model/anchors";
  import type { Rect } from "./model/geometry";
  import { zoomIn, zoomOut } from "./render/scale";
  import type { PageSource } from "./render/source";

  /** Excerpts open at once; the rest behind "Weitere Teile (n)" (F-M2). */
  const OPEN_EXCERPTS = 6;
  /** From this width of the view the map stands beside the excerpts (F-M3). */
  const SIDE_BY_SIDE = 440;

  interface Props {
    source: PageSource;
    content: Document;
    boxes: PlacedBox[];
    number: number | null;
    kind: EvidenceKind | null;
    quoted: string | null;
    /** Boxes of the other sources of the answer in this document, framed in the map. */
    others: { page: number; box: Rect }[];
    /** Open on "Ganze Seite" (no passage, F-M8; no valid anchor, F-M23). */
    whole: boolean;
    /** The first excerpt is drawn (M43). */
    ondrawn?: () => void;
  }

  let { source, content, boxes, number, kind, quoted, others, whole, ondrawn }: Props = $props();

  const excerpts = $derived(excerptsOf(boxes, source.sizes, source.kind));
  let showWhole = $state(false);
  let wholeStart = $state(1);
  let showAll = $state(false);
  let zoom = $state<number | null>(null);
  let fitted = $state(100);
  let width = $state(0);
  let firstDrawn = $state(false);
  let failed = $state<Set<number>>(new Set());

  const inWhole = $derived(whole || showWhole || excerpts.length === 0);
  const open = $derived(showAll ? excerpts : excerpts.slice(0, OPEN_EXCERPTS));
  const pages = $derived([...new Set(excerpts.map((e) => e.page))]);
  const mapBoxes = $derived([
    ...others.filter((o) => pages.includes(o.page)).map((o) => ({ ...o, own: false })),
    ...boxes.map((b) => ({ page: b.page, box: b.box, own: true })),
  ]);
  const shownPercent = $derived(zoom ?? fitted);

  function openPage(page: number) {
    wholeStart = page;
    showWhole = true;
  }

  // Another passage of the same document brings its own excerpts: its first drawn excerpt
  // sets the mark of M43 again, its parts start folded and without failures.
  $effect.pre(() => {
    void excerpts;
    firstDrawn = false;
    failed = new Set();
    showAll = false;
  });

  function drawn(index: number) {
    if (index !== 0 || firstDrawn) return;
    firstDrawn = true;
    ondrawn?.();
  }
</script>

<div class="paged" class:side={width >= SIDE_BY_SIDE} use:size={(w) => (width = w)}>
  {#if inWhole}
    <WholePages
      {source}
      {content}
      boxes={whole ? [] : boxes}
      {number}
      {kind}
      {quoted}
      start={wholeStart}
      onexcerpt={whole || excerpts.length === 0 ? null : () => (showWhole = false)}
    />
  {:else}
    <div class="tools">
      <button type="button" class="tray" onclick={() => openPage(excerpts[0].page)}
        >{t("viewer.actions.wholePage")}</button
      >
      <span class="zoom">
        <button
          type="button"
          class="tray square"
          aria-label={t("viewer.excerpt.zoomOut")}
          disabled={zoom === null}
          onclick={() => (zoom = zoom === null ? null : zoomOut(zoom, fitted))}
          ><svg class="minus" viewBox="0 0 24 24" aria-hidden="true" focusable="false"
            ><path
              d="M5 12h14"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              fill="none"
            /></svg
          ></button
        >
        <span class="percent"
          >{zoom === null
            ? t("viewer.excerpt.fit")
            : t("viewer.excerpt.percent", { percent: shownPercent })}</span
        >
        <button
          type="button"
          class="tray square"
          aria-label={t("viewer.excerpt.zoomIn")}
          disabled={zoomIn(shownPercent) === null}
          onclick={() => (zoom = zoomIn(shownPercent) ?? zoom)}
          ><Icon name="plus" size={18} strokeWidth={2} /></button
        >
      </span>
    </div>
    <div class="layout">
      <PageMap
        {source}
        {pages}
        boxes={mapBoxes}
        draw={firstDrawn}
        vertical={width >= SIDE_BY_SIDE}
        onopen={openPage}
      />
      <div class="excerpts" role="group" aria-label={t("viewer.excerpt.region")}>
        {#each open as excerpt, i (`${excerpt.page}:${excerpt.boxes[0].anchor}`)}
          {@const size = source.sizes[excerpt.page - 1]}
          {#if size && !failed.has(i)}
            <Excerpt
              {source}
              {excerpt}
              {size}
              {zoom}
              {number}
              {kind}
              {quoted}
              ondrawn={() => drawn(i)}
              onerror={() => (failed = new Set([...failed, i]))}
              onfit={i === 0 ? (percent) => (fitted = percent) : undefined}
            />
          {:else}
            <div class="broken" data-jump="">
              <p>{t("viewer.render.page")}</p>
              {#each [...new Set(excerpt.boxes.map((b) => b.text ?? quoted ?? ""))] as text, j (j)}
                <p><mark class:found={kind === "found"}>{text}</mark></p>
              {/each}
            </div>
          {/if}
        {/each}
        {#if !showAll && excerpts.length > OPEN_EXCERPTS}
          <button type="button" class="tray more" onclick={() => (showAll = true)}
            >{t("viewer.excerpt.more", { count: excerpts.length - OPEN_EXCERPTS })}</button
          >
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .paged {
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

  .zoom {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
  }

  .percent {
    min-width: 8ch;
    text-align: center;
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

  .square {
    padding: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  /* "−" has no icon in the shell: drawn like Icon "plus" without its vertical stroke, as
     large as the "+" beside it (18 px, from tokens). */
  .minus {
    width: calc(var(--space-4) + var(--space-half));
    height: calc(var(--space-4) + var(--space-half));
  }

  .tray:disabled {
    color: var(--color-text-muted);
    cursor: default;
  }

  .layout {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .side .layout {
    flex-direction: row;
    align-items: flex-start;
  }

  .excerpts {
    flex: 1 1 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .more {
    align-self: flex-start;
    margin-left: calc(var(--target) + var(--space-1));
  }

  .broken {
    padding: var(--space-3);
    border: 1px solid var(--color-field-on-side);
    border-radius: var(--radius-control);
    background: var(--color-sheet);
    font-family: var(--font-read);
  }

  .broken p {
    margin: 0 0 var(--space-2);
    overflow-wrap: anywhere;
  }

  .broken mark {
    background: var(--color-highlight);
    color: var(--color-highlight-text);
  }

  .broken mark.found {
    background: transparent;
    color: inherit;
    border-bottom: var(--space-half) dashed var(--color-accent-text);
  }
</style>
