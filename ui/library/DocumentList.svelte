<!-- The right column "Dokumente" (L11 to L13; definitions "Gruppen und Reihenfolge",
     "Große Bibliothek"): a search over file name and path (case and NFC/NFD do not
     matter), filters by state with their numbers, groups by watched folder and subfolder.
     Groups where everything is read are collapsed and say so; groups with errors or work
     are open, and so are groups with hits while searching or filtering. Open groups show
     a limited number of rows at once, with "weitere zeigen", so a large library stays fast. -->
<script lang="ts">
  import type { ApiError, LibraryScope } from "$api";
  import { Icon, t, type FileProgress } from "$shell";
  import DocumentRow from "./DocumentRow.svelte";
  import {
    categoryOf,
    pathKey,
    sectionsOf,
    stateOf,
    within,
    type Category,
    type DocumentState,
    type ExcludeTarget,
    type Row,
    type Stage,
  } from "./model";

  interface Props {
    rows: Row[];
    scope: LibraryScope;
    stages: Readonly<Record<string, Stage>>;
    /** The last state of the files in progress by key, for amount and reason (ADR 0328). */
    progress: Readonly<Record<string, FileProgress>>;
    onexclude: (target: ExcludeTarget) => Promise<ApiError | null>;
    /** The heading, so the caller can put the focus on it. */
    heading?: HTMLElement;
  }

  let { rows, scope, stages, progress, onexclude, heading = $bindable() }: Props = $props();

  /** Rows rendered at once in all open groups together while searching or filtering. */
  const ROW_BUDGET = 300;
  /** Rows of an open group without search or filter, and the step of "weitere zeigen". */
  const GROUP_ROWS = 100;
  const FILTERS: ("all" | Category)[] = ["all", "indexed", "working", "failed"];

  let query = $state("");
  let filter = $state<"all" | Category>("all");
  /** Groups the user opened or closed, without and with search or filter. */
  let toggled = $state<Record<string, boolean>>({});
  let toggledFiltering = $state<Record<string, boolean>>({});
  let extra = $state<Record<string, number>>({});
  const uid = $props.id();

  const states = $derived(
    new Map<string, DocumentState>(rows.map((r) => [r.key, stateOf(r.record, stages[r.key])])),
  );
  const counts = $derived.by(() => {
    const result = { all: rows.length, indexed: 0, working: 0, failed: 0 };
    for (const state of states.values()) result[categoryOf(state)] += 1;
    return result;
  });
  /** Sorted once per change of the library, not per key stroke. */
  const sections = $derived(sectionsOf(rows, scope));
  const needle = $derived(query.trim().normalize("NFC").toLowerCase());
  const filtering = $derived(needle !== "" || filter !== "all");

  // A new search or filter opens the groups with hits again.
  $effect(() => {
    void needle;
    void filter;
    toggledFiltering = {};
  });

  const shown = $derived(
    sections
      .map((section) => ({
        ...section,
        groups: section.groups
          .map((group) => ({
            ...group,
            matches: filtering
              ? group.rows.filter(
                  (r) =>
                    (filter === "all" || categoryOf(states.get(r.key)!) === filter) &&
                    (needle === "" || r.search.includes(needle)),
                )
              : group.rows,
          }))
          .filter((group) => group.matches.length > 0),
      }))
      .filter((section) => section.groups.length > 0),
  );

  function healthy(rowsOfGroup: Row[]): boolean {
    return rowsOfGroup.every((r) => states.get(r.key) === "indexed");
  }

  function isOpen(id: string, rowsOfGroup: Row[]): boolean {
    if (filtering) return toggledFiltering[id] ?? true;
    return toggled[id] ?? !healthy(rowsOfGroup);
  }

  function toggle(id: string, rowsOfGroup: Row[]) {
    const next = !isOpen(id, rowsOfGroup);
    if (filtering) toggledFiltering = { ...toggledFiltering, [id]: next };
    else toggled = { ...toggled, [id]: next };
  }

  const openGroups = $derived(
    shown.flatMap((s) => s.groups).filter((g) => isOpen(g.id, g.matches)).length,
  );
  const perGroup = $derived(
    filtering ? Math.max(1, Math.floor(ROW_BUDGET / Math.max(1, openGroups))) : GROUP_ROWS,
  );

  function countIn(path: string): number {
    const key = pathKey(path);
    return rows.filter((r) => within(r.key, key)).length;
  }

  function folderCount(folder: string | null): number {
    return folder === null ? rows.filter((r) => r.folder === null).length : countIn(folder);
  }
</script>

<section class="list" aria-labelledby="{uid}-heading">
  <h2 id="{uid}-heading" bind:this={heading} tabindex="-1">{t("library.list.heading")}</h2>
  <div class="tools">
    <input
      type="search"
      bind:value={query}
      aria-label={t("library.list.search")}
      placeholder={t("library.list.searchPlaceholder")}
    />
    <div class="filters" role="group" aria-label={t("library.list.filterLabel")}>
      {#each FILTERS as name (name)}
        <button type="button" aria-pressed={filter === name} onclick={() => (filter = name)}
          >{t(`library.list.filter.${name}`, { count: counts[name] })}</button
        >
      {/each}
    </div>
  </div>

  {#if shown.length === 0}
    <p class="empty">{t(rows.length === 0 ? "library.list.none" : "library.list.noHits")}</p>
  {/if}
  {#each shown as section (section.folder ?? "")}
    <section class="folder" aria-label={section.folder ?? t("library.list.outside")}>
      {#if section.folder !== null}
        <h3>
          <Icon name="folder" /><span>{section.folder}</span>
          <span class="count"
            >{t("library.documentCount", { count: folderCount(section.folder) })}</span
          >
        </h3>
      {/if}
      {#each section.groups as group, index (group.id)}
        {@const open = isOpen(group.id, group.matches)}
        {@const limit = perGroup + (extra[group.id] ?? 0)}
        {@const bodyId = `${uid}-${section.folder === null ? "out" : scope.folders.findIndex((f) => f.path === section.folder)}-${index}`}
        <div class="group">
          <h4>
            <button
              type="button"
              class="toggle"
              aria-expanded={open}
              aria-controls={bodyId}
              onclick={() => toggle(group.id, group.matches)}
            >
              <Icon name={open ? "down" : "next"} />
              <span class="label"
                >{section.folder === null
                  ? t("library.list.outside")
                  : group.subfolder || t("library.list.rootGroup")}</span
              >
              <span class="count">
                {!open && healthy(group.rows)
                  ? t("library.list.healthy", { count: group.matches.length })
                  : t("library.documentCount", { count: group.matches.length })}
              </span>
            </button>
          </h4>
          {#if open}
            <ul id={bodyId}>
              {#each group.matches.slice(0, limit) as row (row.key)}
                <DocumentRow
                  {row}
                  status={states.get(row.key)!}
                  progress={progress[row.key]}
                  countOf={countIn}
                  {onexclude}
                />
              {/each}
            </ul>
            {#if group.matches.length > limit}
              <button
                type="button"
                class="more"
                onclick={() =>
                  (extra = { ...extra, [group.id]: (extra[group.id] ?? 0) + GROUP_ROWS })}
                >{t("library.list.more", { count: group.matches.length - limit })}</button
              >
            {/if}
          {/if}
        </div>
      {/each}
    </section>
  {/each}
</section>

<style>
  .list {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  h2 {
    margin: 0;
    font-size: var(--text-ui-md);
    line-height: var(--leading-ui-md);
  }

  .tools {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  input {
    width: 100%;
    min-height: var(--target);
    padding: 0 var(--space-3);
    border: 1px solid var(--color-field);
    border-radius: var(--radius-control);
    background: var(--color-sheet);
    color: var(--color-text);
  }

  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .filters button {
    min-height: var(--target);
    min-width: var(--target);
    padding: 0 var(--space-3);
    border: 1px solid var(--color-field);
    border-radius: var(--radius-control);
    background: var(--color-sheet);
    color: var(--color-text);
    cursor: pointer;
  }

  .filters button[aria-pressed="true"] {
    border-color: var(--color-accent-text);
    background: var(--color-accent);
    color: var(--color-on-accent);
    font-weight: 600;
  }

  .empty {
    margin: 0;
    color: var(--color-text-muted);
  }

  .folder {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  h3 {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-2);
    margin: var(--space-2) 0 0;
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
    overflow-wrap: anywhere;
  }

  h3 :global(svg) {
    flex: none;
  }

  h3 span {
    min-width: 0;
  }

  .count {
    color: var(--color-text-muted);
    font-weight: 400;
  }

  .group {
    min-width: 0;
    border: 1px solid var(--color-hairline);
    border-radius: var(--radius-surface);
    background: var(--color-sheet);
  }

  h4 {
    margin: 0;
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
  }

  .toggle {
    width: 100%;
    min-height: var(--target);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-2);
    padding: var(--space-1) var(--space-3);
    border: none;
    border-radius: var(--radius-surface);
    background: transparent;
    color: var(--color-text);
    font: inherit;
    font-weight: 600;
    text-align: left;
    overflow-wrap: anywhere;
    cursor: pointer;
  }

  .toggle :global(svg) {
    flex: none;
  }

  .label {
    min-width: 0;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    border-top: 1px solid var(--color-hairline);
  }

  .more {
    width: 100%;
    min-height: var(--target);
    border: none;
    border-top: 1px solid var(--color-hairline);
    border-radius: 0 0 var(--radius-surface) var(--radius-surface);
    background: transparent;
    color: var(--color-accent-text);
    cursor: pointer;
  }
</style>
