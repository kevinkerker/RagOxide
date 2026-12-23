<!-- Excel (F-M6): each range of the target as a grid with column letters and row numbers,
     the range marked, header rows kept, rows in between left out, further columns named;
     above it the sheet map line. Cell texts exactly as in TableCell.text (M31). -->
<script lang="ts">
  import type { Anchor, Document } from "$api";
  import { t, type EvidenceKind } from "$shell";
  import MarginNumber from "./MarginNumber.svelte";
  import { sheetsOf } from "./model/anchors";
  import { columnName, gridOf, hasCells, inRange, slotsOf, type Grid } from "./model/sheet";

  interface Props {
    content: Document;
    /** Valid sheet anchors of the target, in order. */
    anchors: Extract<Anchor, { type: "sheet" }>[];
    number: number | null;
    kind: EvidenceKind | null;
  }

  let { content, anchors, number, kind }: Props = $props();

  const sheets = $derived(sheetsOf(content));
  let chosen = $state<string | null>(null);
  const shownSheet = $derived(chosen ?? anchors[0]?.sheet ?? sheets[0] ?? "");
  const grids = $derived.by((): Grid[] => {
    const own = chosen === null ? anchors : anchors.filter((a) => a.sheet === chosen);
    if (own.length > 0) return own.map((a) => gridOf(content, a.sheet, a.range));
    return shownSheet ? [gridOf(content, shownSheet, null)] : [];
  });
  const found = $derived(kind === "found");
  /** Cells with more characters wrap; shorter ones (numbers, names) stay on one line. */
  const LONG_CELL = 24;
  const id = $props.id();

  function edges(grid: Grid, row: number, col: number, rowSpan: number, colSpan: number): string {
    const range = grid.range;
    if (!range) return "";
    const out = [];
    if (row <= range.start_row) out.push("top");
    if (row + rowSpan - 1 >= range.end_row) out.push("bottom");
    if (col <= range.start_col) out.push("left");
    if (col + colSpan - 1 >= range.end_col) out.push("right");
    return out.join(" ");
  }
</script>

<div class="sheets">
  {#if sheets.length > 1}
    <label class="field">
      <span>{t("viewer.sheet.choose")}</span>
      <select value={shownSheet} onchange={(event) => (chosen = event.currentTarget.value)}>
        {#each sheets as sheet (sheet)}
          <option value={sheet}>{sheet}</option>
        {/each}
      </select>
    </label>
  {/if}
  {#each grids as grid, g (g)}
    {@const slots = slotsOf(grid)}
    {@const firstMarked = grid.range
      ? grid.rows.find((r) => r.type === "row" && r.row >= grid.range!.start_row)
      : null}
    <section class="grid" aria-labelledby="{id}-{g}" data-jump={grid.range ? "" : undefined}>
      <h3 class="map" id="{id}-{g}">
        {t("viewer.sheet.map", {
          sheet: grid.sheet,
          from: grid.from + 1,
          to: grid.to + 1,
          total: grid.total,
        })}
      </h3>
      {#each grid.more as more (more.from)}
        <p class="line">
          {t("viewer.sheet.moreColumns", {
            count: more.count,
            from: columnName(more.from),
            to: columnName(more.to),
          })}
        </p>
      {/each}
      {#if !hasCells(content, grid.sheet)}
        <p class="line">{t("viewer.sheet.empty", { sheet: grid.sheet })}</p>
      {:else}
        <!-- The grid scrolls with the arrow keys (M53). -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div
          class="box"
          tabindex="0"
          role="region"
          aria-label={t("viewer.sheet.table", { sheet: grid.sheet })}
        >
          <table>
            <thead>
              <tr>
                <th class="corner"></th>
                {#each grid.columns as col (col)}<th scope="col">{columnName(col)}</th>{/each}
              </tr>
            </thead>
            <tbody>
              {#each grid.rows as row, r (r)}
                {#if row.type === "skip"}
                  <tr class="skip">
                    <td colspan={grid.columns.length + 1}>
                      {t("viewer.sheet.skipped", {
                        count: row.to - row.from + 1,
                        from: row.from + 1,
                        to: row.to + 1,
                      })}
                    </td>
                  </tr>
                {:else}
                  <tr>
                    <th scope="row" class="rownum">
                      {#if row === firstMarked && number !== null}<MarginNumber
                          {number}
                          {kind}
                        />{/if}
                      <span>{row.row + 1}</span>
                    </th>
                    {#each slots.get(row.row) ?? [] as slot (`${slot.type === "cell" ? slot.cell.col : slot.col}`)}
                      {#if slot.type === "cell"}
                        {@const cell = slot.cell}
                        {@const hit = inRange(cell, grid.range)}
                        <td
                          rowspan={cell.rowSpan}
                          colspan={cell.colSpan}
                          class:header={cell.header}
                          class:long={cell.text.length > LONG_CELL}
                          class:hit
                          class:found={hit && found}
                          class={hit
                            ? edges(grid, cell.row, cell.col, cell.rowSpan, cell.colSpan)
                            : ""}
                          >{#if hit && cell.text !== ""}<mark class:found>{cell.text}</mark
                            >{:else}{cell.text}{/if}</td
                        >
                      {:else}
                        {@const hit = inRange(slot, grid.range)}
                        <td
                          class:hit
                          class:found={hit && found}
                          class={hit ? edges(grid, slot.row, slot.col, 1, 1) : ""}
                        ></td>
                      {/if}
                    {/each}
                  </tr>
                {/if}
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    </section>
  {/each}
</div>

<style>
  .sheets {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }

  .field {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
  }

  select {
    min-height: var(--target);
    /* WebKit (WKWebView on macOS) ignores min-height on a native select; the fixed height
       keeps the target of 44 px there. */
    height: var(--target);
    padding: 0 var(--space-2);
    border: 1px solid var(--color-field-on-side);
    border-radius: var(--radius-control);
    background: var(--color-sheet);
    color: var(--color-text);
    font: inherit;
    max-width: 100%;
  }

  .grid {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
  }

  .map {
    margin: 0;
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .line {
    margin: 0;
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    color: var(--color-text-muted);
  }

  .box {
    overflow: auto;
    max-height: min(100dvh, var(--view-height, 100dvh));
    background: var(--color-sheet);
    border: 1px solid var(--color-hairline);
    border-radius: var(--radius-control);
  }

  table {
    border-collapse: collapse;
    font-family: var(--font-ui);
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
    color: var(--color-text);
  }

  th,
  td {
    border: 1px solid var(--color-hairline);
    padding: var(--space-1) var(--space-2);
    text-align: left;
    vertical-align: top;
    white-space: nowrap;
  }

  /* Cell texts as written (M31), spaces and line breaks kept; a long note wraps, so it does
     not push the other columns out of the box. */
  td {
    white-space: pre;
  }

  td.long {
    white-space: pre-wrap;
    overflow-wrap: break-word;
    min-width: calc(var(--target) * 4);
  }

  thead th,
  .rownum {
    background: var(--color-side);
    color: var(--color-text-muted);
    font-weight: 600;
    font-size: var(--text-ui-sm);
  }

  .rownum {
    text-align: right;
  }

  .rownum span {
    margin-left: var(--space-1);
  }

  td.header {
    font-weight: 600;
  }

  td.hit {
    background: var(--color-highlight);
    color: var(--color-highlight-text);
  }

  td.hit.found {
    background: transparent;
    color: inherit;
  }

  td.top {
    border-top: var(--line-strong) solid var(--color-accent-text);
  }

  td.bottom {
    border-bottom: var(--line-strong) solid var(--color-accent-text);
  }

  td.left {
    border-left: var(--line-strong) solid var(--color-accent-text);
  }

  td.right {
    border-right: var(--line-strong) solid var(--color-accent-text);
  }

  td.found.top,
  td.found.bottom,
  td.found.left,
  td.found.right {
    border-style: dashed;
  }

  mark {
    background: transparent;
    color: inherit;
  }

  .skip td {
    font-style: italic;
    color: var(--color-text-muted);
    white-space: normal;
  }
</style>
