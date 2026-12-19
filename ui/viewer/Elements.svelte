<!-- Elements of a document as text (F-M5): headings as headings from h3 on, list items as
     a list with roles (F-M20), tables from their cells, pictures as "[Bild]" with their
     text. Marked elements carry a mark and the source number at the left margin (M26).
     Text is always set as text, never as HTML (M28). -->
<script lang="ts">
  import type { Element, Table } from "$api";
  import { t, type EvidenceKind } from "$shell";
  import MarginNumber from "./MarginNumber.svelte";
  import { blocksOf, headingTag } from "./model/text";

  interface Props {
    elements: Element[];
    indices: number[];
    marked: ReadonlySet<number>;
    number: number | null;
    kind: EvidenceKind | null;
  }

  let { elements, indices, marked, number, kind }: Props = $props();

  const blocks = $derived(blocksOf(indices, elements));
  const found = $derived(kind === "found");

  /** Rows of a table with the cells starting in them; places under a span are left out. */
  function rowsOf(table: Table) {
    const rows = Array.from({ length: Math.max(0, table.num_rows) }, () => [] as Table["cells"]);
    for (const cell of table.cells) rows[cell.row]?.push(cell);
    for (const row of rows) row.sort((a, b) => a.col - b.col);
    return rows;
  }
</script>

{#snippet margin(index: number)}
  <span class="margin">
    {#if marked.has(index) && number !== null}<MarginNumber {number} {kind} />{/if}
  </span>
{/snippet}

{#snippet body(index: number)}
  {@const element = elements[index]}
  {@const hit = marked.has(index)}
  {#if element.kind.type === "heading"}
    <svelte:element this={headingTag(element.kind.level)} class="heading" data-element={index}>
      {#if hit}<mark class:found>{element.text}</mark>{:else}{element.text}{/if}
    </svelte:element>
  {:else if element.kind.type === "table"}
    {@const table = element.kind}
    <div class="table" data-element={index}>
      {#if hit}
        <mark class="block" class:found>{@render grid(table)}</mark>
      {:else}
        {@render grid(table)}
      {/if}
    </div>
  {:else if element.kind.type === "picture"}
    <p data-element={index}>
      {#if hit}<mark class:found>{t("viewer.text.picture")} {element.text}</mark>{:else}{t(
          "viewer.text.picture",
        )}
        {element.text}{/if}
    </p>
  {:else}
    <p data-element={index} class:caption={element.kind.type === "caption"}>
      {#if hit}<mark class:found>{element.text}</mark>{:else}{element.text}{/if}
    </p>
  {/if}
{/snippet}

{#snippet grid(table: Table)}
  <table>
    <tbody>
      {#each rowsOf(table) as row, r (r)}
        <tr>
          {#each row as cell (`${cell.row}:${cell.col}`)}
            {#if cell.column_header || cell.row_header}
              <th rowspan={cell.row_span} colspan={cell.col_span}>{cell.text}</th>
            {:else}
              <td rowspan={cell.row_span} colspan={cell.col_span}>{cell.text}</td>
            {/if}
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
{/snippet}

<div class="elements">
  {#each blocks as block (block.type === "list" ? `l${block.items[0]}` : `e${block.index}`)}
    {#if block.type === "list"}
      <div class="list" role="list">
        {#each block.items as index (index)}
          <div class="row" role="listitem" data-jump={marked.has(index) ? "" : undefined}>
            {@render margin(index)}
            <div class="item">{@render body(index)}</div>
          </div>
        {/each}
      </div>
    {:else}
      <div class="row" data-jump={marked.has(block.index) ? "" : undefined}>
        {@render margin(block.index)}
        <div class="content">{@render body(block.index)}</div>
      </div>
    {/if}
  {/each}
</div>

<style>
  .elements {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    font-family: var(--font-read);
    font-size: var(--text-read);
    line-height: var(--leading-read);
    color: var(--color-text);
  }

  .row {
    display: grid;
    grid-template-columns: var(--target) minmax(0, 1fr);
    column-gap: var(--space-2);
    content-visibility: auto;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .item {
    display: list-item;
    list-style: disc;
    margin-left: var(--space-5);
    min-width: 0;
  }

  .content {
    min-width: 0;
  }

  .margin {
    justify-self: end;
    padding-top: var(--space-1);
  }

  p,
  .heading {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .heading {
    font-size: var(--text-read-heading);
    line-height: var(--leading-read);
    font-weight: 600;
  }

  .caption {
    font-size: var(--text-quote);
    line-height: var(--leading-quote);
    font-style: italic;
  }

  .table {
    overflow-x: auto;
  }

  table {
    border-collapse: collapse;
    font-family: var(--font-ui);
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
  }

  th,
  td {
    border: 1px solid var(--color-field);
    padding: var(--space-1) var(--space-2);
    text-align: left;
    vertical-align: top;
    overflow-wrap: anywhere;
  }

  th {
    font-weight: 600;
  }

  mark {
    background: var(--color-highlight);
    color: var(--color-highlight-text);
    border-radius: var(--radius-mark);
    padding: var(--space-half) 0;
    box-shadow: inset 0 calc(-1 * var(--space-half)) 0 var(--color-highlight-edge);
    box-decoration-break: clone;
    -webkit-box-decoration-break: clone;
  }

  mark.block {
    display: block;
    padding: var(--space-1);
  }

  mark.block th,
  mark.block td {
    color: var(--color-highlight-text);
  }

  /* Only found, not cited (ADR 0046): dashed, no yellow. */
  mark.found {
    background: transparent;
    color: inherit;
    box-shadow: none;
    border-bottom: var(--space-half) dashed var(--color-accent-text);
  }

  mark.block.found {
    border: var(--space-half) dashed var(--color-accent-text);
  }
</style>
