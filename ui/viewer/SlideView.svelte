<!-- PowerPoint (F-M7): each slide as the text of its elements under "Folie n von m", below
     it "Notizen"; marked is only the part the anchor names (in_notes, ADR 0098). Slides of
     the target in the order of its anchors, slides in between left out. -->
<script lang="ts">
  import type { Anchor, Document } from "$api";
  import { t, type EvidenceKind } from "$shell";
  import { tick } from "svelte";
  import Elements from "./Elements.svelte";
  import { firstPassage, jumpTo } from "./render/jump";
  import { partsOf, slideRows, slidesOf, type SlideRow } from "./model/slides";

  interface Props {
    content: Document;
    /** Valid slide anchors of the target, in order. */
    anchors: Extract<Anchor, { type: "slide" }>[];
    number: number | null;
    kind: EvidenceKind | null;
  }

  let { content, anchors, number, kind }: Props = $props();

  let showAll = $state(false);
  let root = $state<HTMLElement>();
  const id = $props.id();
  const slides = $derived(slidesOf(content));
  const parts = $derived(partsOf(anchors));
  const rows = $derived<SlideRow[]>(
    showAll || parts.length === 0
      ? slides.map((s) => ({ type: "slide", slide: s.slide }))
      : slideRows(parts),
  );

  function markedOf(slide: number, inNotes: boolean): Set<number> {
    if (!parts.some((p) => p.slide === slide && p.inNotes === inNotes)) return new Set();
    const s = slides[slide - 1];
    return new Set(inNotes ? s.notes : s.body);
  }

  async function toggle() {
    showAll = !showAll;
    await tick();
    jumpTo(firstPassage(root));
  }
</script>

<div class="slides" bind:this={root}>
  {#if parts.length > 0}
    <button type="button" class="tray" onclick={toggle}>
      {showAll ? t("viewer.actions.excerpt") : t("viewer.actions.wholeDocument")}
    </button>
  {/if}
  {#each rows as row (row.type === "slide" ? `s${row.slide}` : `k${row.from}`)}
    {#if row.type === "skip"}
      <p class="line">
        {t("viewer.slides.skipped", { count: row.to - row.from + 1, from: row.from, to: row.to })}
      </p>
    {:else}
      {@const slide = slides[row.slide - 1]}
      {@const inNotes = parts.some((p) => p.slide === row.slide && p.inNotes)}
      <section class="slide" aria-labelledby="{id}-{row.slide}">
        <h3 id="{id}-{row.slide}">
          {t("viewer.slides.heading", { slide: row.slide, total: slides.length })}
        </h3>
        {#if inNotes}
          <p class="line">{t("viewer.slides.fromNotes", { slide: row.slide })}</p>
          {#if slide.body.length === 0}<p class="line">{t("viewer.slides.emptySlide")}</p>{/if}
        {/if}
        <div class="part" class:hit={markedOf(row.slide, false).size > 0}>
          <Elements
            elements={content.elements}
            indices={slide.body}
            marked={markedOf(row.slide, false)}
            {number}
            {kind}
          />
        </div>
        <h4>{t("viewer.slides.notes")}</h4>
        <div class="part notes" class:hit={markedOf(row.slide, true).size > 0}>
          {#if slide.notes.length === 0}
            <p class="line">{t("viewer.slides.noNotes")}</p>
          {:else}
            <Elements
              elements={content.elements}
              indices={slide.notes}
              marked={markedOf(row.slide, true)}
              {number}
              {kind}
            />
          {/if}
        </div>
      </section>
    {/if}
  {/each}
</div>

<style>
  .slides {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .tray {
    align-self: flex-start;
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

  .slide {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-4) var(--space-4) var(--space-4) 0;
    background: var(--color-sheet);
    border: 1px solid var(--color-hairline);
    border-radius: var(--radius-control);
  }

  h3,
  h4 {
    margin: 0 0 0 calc(var(--target) + var(--space-2));
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
    font-weight: 600;
  }

  h4 {
    padding-top: var(--space-2);
    border-top: 1px solid var(--color-hairline);
    color: var(--color-text-muted);
  }

  .line {
    margin: 0 0 0 calc(var(--target) + var(--space-2));
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    color: var(--color-text-muted);
  }

  .part.hit {
    border-left: var(--line-strong) solid var(--color-accent-text);
  }
</style>
