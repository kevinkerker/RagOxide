<!-- Text excerpt and whole document (F-M5) for DOCX, HTML and Markdown, and the reading
     version of every format (F-M12), for PDF and image by pages. The excerpt runs from the
     first to the last marked element with one element around, cut with dashed edges. -->
<script lang="ts">
  import type { Document } from "$api";
  import { t, type EvidenceKind } from "$shell";
  import { tick } from "svelte";
  import Elements from "./Elements.svelte";
  import { firstPassage, jumpTo } from "./render/jump";
  import { excerptIndices, headingAfter, headingBefore, pageOf, shown } from "./model/text";

  interface Props {
    content: Document;
    marked: ReadonlySet<number>;
    number: number | null;
    kind: EvidenceKind | null;
    /** Split by pages with a heading each (reading version of PDF and image). */
    byPages: boolean;
    /** Open on the whole document. */
    whole: boolean;
  }

  let { content, marked, number, kind, byPages, whole }: Props = $props();

  let showWhole = $state(false);
  let root = $state<HTMLElement>();

  /** "Ganzes Dokument" scrolls to the passage, "Ausschnitt" back to it (M27). */
  async function toggle() {
    showWhole = !showWhole;
    await tick();
    jumpTo(firstPassage(root));
  }
  const elements = $derived(content.elements);
  const excerpt = $derived(excerptIndices(elements, marked));
  const inWhole = $derived(whole || showWhole || excerpt.length === 0);
  const indices = $derived(
    inWhole ? elements.flatMap((element, i) => (shown(element, i, marked) ? [i] : [])) : excerpt,
  );
  const cutBefore = $derived(!inWhole && excerpt.length > 0 && excerpt[0] > firstShown());
  const cutAfter = $derived(!inWhole && excerpt.length > 0 && excerpt.at(-1)! < lastShown());

  function firstShown(): number {
    return elements.findIndex((element, i) => shown(element, i, marked));
  }

  function lastShown(): number {
    for (let i = elements.length - 1; i >= 0; i--) if (shown(elements[i], i, marked)) return i;
    return -1;
  }

  /** The indices grouped by the page they start on, in order. */
  const groups = $derived.by(() => {
    if (!byPages) return [{ page: null as number | null, indices }];
    const out: { page: number | null; indices: number[] }[] = [];
    for (const index of indices) {
      const page = pageOf(elements[index]);
      const last = out.at(-1);
      if (last && last.page === page) last.indices.push(index);
      else out.push({ page, indices: [index] });
    }
    return out;
  });
</script>

<div class="text" bind:this={root}>
  {#if excerpt.length > 0 && !whole}
    <button type="button" class="tray" onclick={toggle}>
      {showWhole ? t("viewer.actions.excerpt") : t("viewer.actions.wholeDocument")}
    </button>
  {/if}
  {#if indices.length === 0}
    <p class="line">{t("viewer.text.empty")}</p>
  {:else}
    <div class="sheet" class:cut-before={cutBefore} class:cut-after={cutAfter}>
      {#if cutBefore}
        {@const heading = headingBefore(elements, excerpt[0])}
        <p class="line">
          {heading === null ? t("viewer.text.start") : t("viewer.text.before", { heading })}
        </p>
      {/if}
      {#each groups as group, g (g)}
        {#if group.page !== null}
          <h3 class="page">{t("viewer.text.page", { page: group.page })}</h3>
        {/if}
        <Elements {elements} indices={group.indices} {marked} {number} {kind} />
      {/each}
      {#if cutAfter}
        {@const heading = headingAfter(elements, excerpt.at(-1)!)}
        <p class="line">
          {heading === null ? t("viewer.text.end") : t("viewer.text.after", { heading })}
        </p>
      {/if}
    </div>
  {/if}
</div>

<style>
  .text {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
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

  .sheet {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4) var(--space-4) var(--space-4) 0;
    background: var(--color-sheet);
    border: 1px solid var(--color-hairline);
    border-radius: var(--radius-control);
  }

  /* Dashed cut edges where the excerpt leaves out text (F-M5). */
  .cut-before {
    border-top: var(--space-half) dashed var(--color-field);
  }

  .cut-after {
    border-bottom: var(--space-half) dashed var(--color-field);
  }

  .line {
    margin: 0 0 0 calc(var(--target) + var(--space-2));
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    color: var(--color-text-muted);
    overflow-wrap: anywhere;
  }

  .page {
    margin: 0 0 0 calc(var(--target) + var(--space-2));
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
    font-weight: 600;
    color: var(--color-text-muted);
  }
</style>
