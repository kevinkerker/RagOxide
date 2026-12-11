<!-- The library in the main area (package L, ADR 0025, 0048, 0051, 0052; design study
     "Bibliothek", variant 4 "Stand und Liste"). Left (narrow: on top) the state with
     everything to do: folders, failed files, exclusions; right (narrow: below) one list of
     all documents. Data from `get_scope` and `list_documents`, kept current through
     `ingest_progress`, `scope_changed` and `settings_changed` without reloading; whether a
     run is going on comes from the shell (`libraryStatus.ingest`). A new error brings no
     extra notice (ADR 0052): it shows in "Fehlgeschlagen" and in the list only. -->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import {
    backend,
    isApiError,
    isCancelled,
    newOperationId,
    type ApiError,
    type DocumentRecord,
    type LibraryScope,
    type ScopeEvent,
  } from "$api";
  import { libraryStatus, removedExclusions, t, viewport } from "$shell";
  import Action from "./Action.svelte";
  import Details from "./Details.svelte";
  import DocumentList from "./DocumentList.svelte";
  import FolderCard from "./FolderCard.svelte";
  import Section from "./Section.svelte";
  import UndoBar from "./UndoBar.svelte";
  import {
    countIn,
    isFailed,
    isTerminal,
    parentOf,
    pathKey,
    removedWith,
    visibleRows,
    within,
    type ExcludeTarget,
    type Row,
    type Stage,
  } from "./model";
  import { subscribe } from "./subscribe";

  let scope = $state<LibraryScope | null>(null);
  let documents = $state.raw<DocumentRecord[] | null>(null);
  let loadError = $state<ApiError | null>(null);
  /** Running stage per file key, and the files of the running synchronisation (terminal or not). */
  let stages = $state.raw<Record<string, Stage>>({});
  let run = $state.raw<Record<string, boolean>>({});
  /** Folders deregistered in this session: their documents leave the list at once (L07). */
  let hidden = $state<string[]>([]);
  let undo = $state<{ seq: number; path: string; name: string; count: number | null } | null>(null);
  let undoFailed = $state(false);
  let undoButton = $state<HTMLButtonElement>();
  let listHeading = $state<HTMLElement>();
  let addButton = $state<HTMLButtonElement>();
  let adding = $state(false);
  let addFailure = $state<ApiError | null>(null);
  let retrying = $state(false);
  let retryFailure = $state<ApiError | null>(null);
  let includeFailure = $state<Record<string, ApiError>>({});
  let open = $state({ folders: true, failed: true, excluded: false });
  let seq = 0;
  /** The line after an exclusion; also what the live region announces (L35). */
  const undoText = $derived(
    undo === null
      ? ""
      : undo.count === null
        ? t("library.undo.file", { name: undo.name })
        : t("library.undo.folder", { name: undo.name, count: undo.count }),
  );

  // Events change these at once; the reactive copies follow in batches, so a run over
  // thousands of files does not rebuild the list per event.
  let stagesNow: Record<string, Stage> = {};
  let runNow: Record<string, boolean> = {};
  let flushTimer: ReturnType<typeof setTimeout> | undefined;
  let documentsTimer: ReturnType<typeof setTimeout> | undefined;
  let scopeTimer: ReturnType<typeof setTimeout> | undefined;

  function asError(error: unknown): ApiError {
    return isApiError(error) ? error : { kind: "io", message: String(error) };
  }

  async function loadDocuments() {
    try {
      documents = await backend.api.list_documents();
    } catch (error) {
      if (documents === null) loadError = asError(error);
    }
  }

  async function loadScope() {
    try {
      scope = await backend.api.get_scope();
    } catch (error) {
      if (scope === null) loadError = asError(error);
    }
  }

  async function load() {
    loadError = null;
    await Promise.all([loadDocuments(), loadScope()]);
  }

  function flush() {
    flushTimer = undefined;
    stages = { ...stagesNow };
    run = { ...runNow };
  }

  function flushLater() {
    flushTimer ??= setTimeout(flush, 50);
  }

  function documentsLater() {
    clearTimeout(documentsTimer);
    documentsTimer = setTimeout(() => void loadDocuments(), 100);
  }

  function scopeLater() {
    clearTimeout(scopeTimer);
    scopeTimer = setTimeout(() => void loadScope(), 50);
  }

  /** A folder became readable or unreadable: shown at once, `get_scope` follows. */
  function applyScope(event: ScopeEvent) {
    if (!scope || event.type === "exclusion_removed") return;
    const status =
      event.type === "folder_available"
        ? ({ type: "available" } as const)
        : ({ type: "unavailable", kind: event.kind, message: event.message } as const);
    scope = {
      ...scope,
      folders: scope.folders.map((f) =>
        pathKey(f.path) === pathKey(event.folder) ? { ...f, status } : f,
      ),
    };
  }

  onMount(() => {
    void load();
    const stop = subscribe({
      ingest_progress: ({ event }) => {
        const key = pathKey(event.path);
        const terminal = isTerminal(event.status);
        runNow[key] = terminal;
        if (terminal) {
          delete stagesNow[key];
          documentsLater();
        } else {
          stagesNow[key] = event.status.type as Stage;
        }
        flushLater();
      },
      scope_changed: ({ event }) => {
        applyScope(event);
        scopeLater();
      },
      settings_changed: () => scopeLater(),
    });
    return () => {
      stop();
      clearTimeout(flushTimer);
      clearTimeout(documentsTimer);
      clearTimeout(scopeTimer);
    };
  });

  // The run is over (the shell says so, also after a cancel): no file reads any more.
  $effect(() => {
    if (libraryStatus.ingest === null) {
      stagesNow = {};
      runNow = {};
      clearTimeout(flushTimer);
      flush();
    }
  });

  const rows = $derived<Row[]>(scope && documents ? visibleRows(documents, scope, hidden) : []);
  const failedRows = $derived(rows.filter((row) => isFailed(row.record)));
  const empty = $derived(scope !== null && scope.folders.length === 0 && rows.length === 0);

  /** Files of `folder` in the running synchronisation: done and in all. */
  function readingOf(folder: string): { completed: number; total: number } | null {
    if (libraryStatus.ingest === null) return null;
    const key = pathKey(folder);
    let total = 0;
    let completed = 0;
    for (const [file, terminal] of Object.entries(run)) {
      if (!within(file, key)) continue;
      total += 1;
      if (terminal) completed += 1;
    }
    return total > 0 ? { completed, total } : null;
  }

  /** "Ordner anmelden": the folder dialog for `watch`, then `add_folder`. */
  async function addFolder() {
    if (adding) return;
    adding = true;
    addFailure = null;
    try {
      const path = await backend.api.pick_folder({ purpose: "watch", start: null });
      if (path !== null) {
        scope = await backend.api.add_folder({ path });
        hidden = hidden.filter((h) => !within(h, pathKey(path)));
      }
    } catch (error) {
      addFailure = asError(error);
    } finally {
      adding = false;
    }
  }

  /** Excludes at once, without asking; "Rückgängig" follows (ADR 0051). */
  async function exclude(target: ExcludeTarget): Promise<ApiError | null> {
    try {
      scope = await backend.api.exclude({ path: target.path });
    } catch (error) {
      return asError(error);
    }
    undoFailed = false;
    undo = { seq: ++seq, path: target.path, name: target.name, count: target.count };
    await tick();
    undoButton?.focus();
    return null;
  }

  async function undoExclusion() {
    const current = undo;
    if (!current) return;
    try {
      scope = await backend.api.include({ path: current.path });
      undo = null;
      await tick();
      listHeading?.focus();
    } catch {
      undoFailed = true;
    }
  }

  async function include(path: string) {
    try {
      scope = await backend.api.include({ path });
      includeFailure = Object.fromEntries(
        Object.entries(includeFailure).filter(([failed]) => failed !== path),
      );
    } catch (error) {
      includeFailure = { ...includeFailure, [path]: asError(error) };
    }
  }

  /** "Erneut versuchen": every failed file again (`retry_failed`), one button for all. */
  async function retry() {
    if (retrying) return;
    retrying = true;
    retryFailure = null;
    try {
      await backend.api.sync({ op: newOperationId(), mode: "retry_failed" });
    } catch (error) {
      if (!isCancelled(error)) retryFailure = asError(error);
    } finally {
      retrying = false;
      void loadDocuments();
    }
  }

  async function removed(next: LibraryScope, folder: string) {
    scope = next;
    hidden = [...hidden, pathKey(folder)];
    await tick();
    addButton?.focus();
  }

  function synced() {
    void loadDocuments();
    void loadScope();
  }
</script>

<h1>{t("library.title")}</h1>
<!-- Always there, so a screen reader hears the exclusion with "Rückgängig" (L35). -->
<p class="visually-hidden" role="status">{undoText}</p>

{#snippet removedNotes()}
  {#if removedExclusions.paths.length > 0}
    <ul class="notes">
      {#each removedExclusions.paths as path (path)}
        <li class="note">
          <p>{t("library.excluded.removedNote", { path })}</p>
          <Action onclick={() => void removedExclusions.acknowledge(path).catch(() => {})}
            >{t("library.excluded.acknowledge")}</Action
          >
        </li>
      {/each}
    </ul>
  {/if}
{/snippet}

{#snippet addFolderButton()}
  <Action bind:element={addButton} disabled={adding} onclick={addFolder}
    >{t("library.addFolder")}</Action
  >
{/snippet}

{#snippet addFolderFailure()}
  {#if addFailure}
    <div class="failure">
      <p>{t("library.addFailed")}</p>
      <Details text={addFailure.message} />
    </div>
  {/if}
{/snippet}

{#if loadError && (scope === null || documents === null)}
  <div class="message">
    <p>{t("library.loadFailed")}</p>
    <Details text={loadError.message} />
    <div><Action onclick={load}>{t("library.reload")}</Action></div>
  </div>
{:else if scope === null || documents === null}
  <p class="message">{t("library.loading")}</p>
{:else if empty}
  <section class="empty" aria-labelledby="library-empty">
    <h2 id="library-empty">{t("library.empty.heading")}</h2>
    <p>{t("library.empty.text")}</p>
    <div class="row">
      <Action primary bind:element={addButton} disabled={adding} onclick={addFolder}
        >{t("library.addFolder")}</Action
      >
    </div>
    {@render addFolderFailure()}
    {@render removedNotes()}
  </section>
{:else}
  {#if undo}
    <div class="undo-place">
      {#key undo.seq}
        <UndoBar
          text={undoText}
          bind:button={undoButton}
          onundo={undoExclusion}
          onexpire={() => (undo = null)}
        />
      {/key}
      {#if undoFailed}<p class="failure">{t("library.undo.failed")}</p>{/if}
    </div>
  {/if}
  <div class="columns" class:stacked={viewport.mode === "narrow"}>
    <div class="state">
      <Section
        title={t("library.folders.heading")}
        bind:open={open.folders}
        actions={addFolderButton}
      >
        {@render addFolderFailure()}
        {#each scope.folders as folder (folder.path)}
          <FolderCard
            {folder}
            count={countIn(rows, folder.path)}
            removeCount={removedWith(rows, scope, folder.path)}
            reading={readingOf(folder.path)}
            onscope={(next) => (scope = next)}
            onremoved={(next) => removed(next, folder.path)}
            onsynced={synced}
          />
        {/each}
      </Section>

      {#if failedRows.length > 0}
        {#snippet retryButton()}
          <Action disabled={retrying} onclick={retry}>{t("library.failed.retry")}</Action>
        {/snippet}
        <Section
          title={t("library.failed.heading", { count: failedRows.length })}
          bind:open={open.failed}
          actions={retryButton}
        >
          {#if retryFailure}
            <div class="failure">
              <p>{t("library.failed.retryFailed")}</p>
              <Details text={retryFailure.message} />
            </div>
          {/if}
          <ul class="items">
            {#each failedRows as row (row.key)}
              {@const status = row.record.status}
              <li class="item">
                <p class="name">{row.name}</p>
                <p class="muted">
                  {t("library.failed.folder", { folder: parentOf(row.record.path) })}
                </p>
                {#if status.type === "failed"}
                  <p>{t(`library.fileError.${status.kind}`)}</p>
                  <Details text={status.message} />
                {/if}
                {#if row.folder !== null}
                  <div class="row">
                    <Action
                      onclick={() =>
                        void exclude({ path: row.record.path, name: row.name, count: null })}
                      >{t("library.failed.exclude")}</Action
                    >
                  </div>
                {/if}
              </li>
            {/each}
          </ul>
        </Section>
      {/if}

      <Section
        title={t("library.excluded.heading", { count: scope.excluded.length })}
        bind:open={open.excluded}
        notes={removedNotes}
      >
        {#if scope.excluded.length === 0}
          <p class="muted">{t("library.excluded.none")}</p>
        {:else}
          <ul class="items">
            {#each scope.excluded as path (path)}
              <li class="item">
                <p class="path">{path}</p>
                <div class="row">
                  <Action onclick={() => include(path)}>{t("library.excluded.include")}</Action>
                </div>
                {#if includeFailure[path]}
                  <div class="failure">
                    <p>{t("library.excluded.includeFailed")}</p>
                    <Details text={includeFailure[path].message} />
                  </div>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
      </Section>
    </div>

    <DocumentList {rows} {scope} {stages} onexclude={exclude} bind:heading={listHeading} />
  </div>
{/if}

<style>
  h1 {
    margin-bottom: var(--space-4);
  }

  p {
    margin: 0;
  }

  .message,
  .empty {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    max-width: var(--page-max);
  }

  .empty h2 {
    margin: 0;
    font-size: var(--text-ui-md);
    line-height: var(--leading-ui-md);
  }

  .columns {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
    align-items: start;
    gap: var(--space-6);
  }

  .columns.stacked {
    grid-template-columns: minmax(0, 1fr);
  }

  .state {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    min-width: 0;
  }

  .undo-place {
    position: sticky;
    top: 0;
    z-index: 4;
    margin-bottom: var(--space-4);
    padding-top: var(--space-1);
    background: var(--color-frame);
  }

  .notes,
  .items {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .note {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2) var(--space-3);
    padding: var(--space-2) var(--space-2) var(--space-2) var(--space-4);
    border: 1px solid var(--color-warning-text);
    border-radius: var(--radius-surface);
    background: var(--color-warning);
    color: var(--color-warning-text);
    overflow-wrap: anywhere;
  }

  .note p {
    flex: 1 1 auto;
    min-width: 0;
  }

  .item {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--color-hairline);
    border-radius: var(--radius-surface);
    background: var(--color-sheet);
    overflow-wrap: anywhere;
  }

  .name {
    font-weight: 600;
  }

  .muted {
    color: var(--color-text-muted);
  }

  .path {
    overflow-wrap: anywhere;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .failure {
    color: var(--color-danger-text);
    overflow-wrap: anywhere;
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    padding: 0;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
    border: 0;
  }
</style>
