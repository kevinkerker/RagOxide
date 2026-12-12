<!-- One document of the list (L12, L14, L15; definition "Zeilenmenü"): the file name opens
     it in the document view, the full path is its description, the state stands as word
     and sign. The menu "…" shows it in the document, opens the file, shows it in its
     folder, excludes the file or its subfolder. A refusal stands as a sentence at the row. -->
<script lang="ts">
  import { tick } from "svelte";
  import { backend, type ApiError } from "$api";
  import { evidence, Icon, t } from "$shell";
  import Glyph from "./Glyph.svelte";
  import { menu, placeMenu } from "./menu";
  import { subfolderOf, type DocumentState, type ExcludeTarget, type Row } from "./model";

  interface Props {
    row: Row;
    status: DocumentState;
    /** Documents in a folder, for "Unterordner … ausschließen (n Dokumente)". */
    countOf: (path: string) => number;
    /** Excludes at once; resolves with the refusal, `null` if it worked. */
    onexclude: (target: ExcludeTarget) => Promise<ApiError | null>;
  }

  let { row, status, countOf, onexclude }: Props = $props();

  let open = $state(false);
  let failure = $state<string | null>(null);
  let button = $state<HTMLButtonElement>();
  const pathId = $props.id();
  const subfolder = $derived(subfolderOf(row));
  /** Counted only while the menu is open: a large list has many rows. */
  const subfolderCount = $derived(open && subfolder ? countOf(subfolder.path) : 0);
  /** Excluding is offered only for documents of the library, inside a watched folder (ADR 0085). */
  const excludable = $derived(row.folder !== null);

  function close(restore: boolean) {
    open = false;
    if (restore) void tick().then(() => button?.focus());
  }

  function show() {
    open = false;
    evidence.open({
      document: row.record.id,
      anchors: [],
      contentHash: row.record.content_hash,
      number: null,
      kind: null,
    });
  }

  async function run(action: "open" | "reveal") {
    close(true);
    failure = null;
    try {
      if (action === "open") await backend.api.open_document({ id: row.record.id });
      else await backend.api.reveal_document({ id: row.record.id });
    } catch (error) {
      const missing = (error as ApiError | undefined)?.kind === "not_found";
      failure = missing
        ? t("library.list.missing")
        : t(action === "open" ? "library.list.openFailed" : "library.list.revealFailed");
    }
  }

  async function exclude(target: ExcludeTarget) {
    open = false;
    failure = null;
    const refused = await onexclude(target);
    if (refused) {
      failure = t("library.list.excludeFailed");
      void tick().then(() => button?.focus());
    }
  }

  const SIGN: Record<DocumentState, "check" | "pending" | "busy" | "error"> = {
    indexed: "check",
    queued: "pending",
    parsing: "busy",
    chunking: "busy",
    embedding: "busy",
    indexing: "busy",
    failed: "error",
  };
</script>

<li class="row" data-state={status}>
  <button type="button" class="name" aria-describedby={pathId} onclick={show}>{row.name}</button>
  <span id={pathId} class="visually-hidden">{row.record.path}</span>
  <span class="state">
    {#if SIGN[status] === "error"}<Icon name="error" />{:else}<Glyph
        name={SIGN[status] as "check" | "pending" | "busy"}
      />{/if}{t(`library.list.state.${status}`)}
  </span>
  <div class="anchor">
    <button
      bind:this={button}
      type="button"
      class="more"
      aria-haspopup="menu"
      aria-expanded={open}
      aria-label={t("library.list.menu", { name: row.name })}
      onclick={() => (open ? close(false) : (open = true))}><Icon name="more" /></button
    >
    {#if open}
      <ul class="menu" role="menu" use:menu={{ close, button }} use:placeMenu>
        <li role="none">
          <button type="button" role="menuitem" onclick={show}>{t("library.list.show")}</button>
        </li>
        <li role="none">
          <button type="button" role="menuitem" onclick={() => run("open")}
            >{t("library.list.open")}</button
          >
        </li>
        <li role="none">
          <button type="button" role="menuitem" onclick={() => run("reveal")}
            >{t("library.list.reveal")}</button
          >
        </li>
        {#if excludable}
          <li role="none">
            <button
              type="button"
              role="menuitem"
              onclick={() => exclude({ path: row.record.path, name: row.name, count: null })}
              >{t("library.list.excludeFile")}</button
            >
          </li>
          {#if subfolder}
            <li role="none">
              <button
                type="button"
                role="menuitem"
                onclick={() =>
                  exclude({ path: subfolder.path, name: subfolder.name, count: subfolderCount })}
                >{t("library.list.excludeSubfolder", {
                  name: subfolder.name,
                  count: subfolderCount,
                })}</button
              >
            </li>
          {/if}
        {/if}
      </ul>
    {/if}
  </div>
  {#if failure}<p class="failure">{failure}</p>{/if}
</li>

<style>
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    column-gap: var(--space-2);
    padding: 0 var(--space-1) 0 var(--space-2);
    border-bottom: 1px solid var(--color-hairline);
  }

  .row:last-child {
    border-bottom: none;
  }

  .name {
    min-height: var(--target);
    min-width: var(--target);
    padding: var(--space-2) var(--space-2);
    border: none;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--color-text);
    text-align: left;
    overflow-wrap: anywhere;
    cursor: pointer;
  }

  .name:hover {
    text-decoration: underline;
  }

  .state {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    color: var(--color-text-muted);
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    text-align: right;
  }

  .state :global(svg) {
    flex: none;
  }

  [data-state="failed"] .state {
    color: var(--color-danger-text);
  }

  [data-state="indexed"] .state {
    color: var(--color-success-text);
  }

  .anchor {
    position: relative;
  }

  .more {
    width: var(--target);
    height: var(--target);
    display: flex;
    align-items: center;
    justify-content: center;
    border: 1px solid transparent;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--color-text);
    cursor: pointer;
  }

  .more:hover,
  .more[aria-expanded="true"] {
    border-color: var(--color-field);
  }

  .menu {
    position: absolute;
    right: 0;
    z-index: 5;
    width: max-content;
    max-width: min(var(--page-max), calc(100vw - var(--space-6)));
    margin: 0;
    padding: var(--space-1);
    list-style: none;
    border: 1px solid var(--color-field);
    border-radius: var(--radius-surface);
    background: var(--color-sheet);
  }

  .menu {
    top: 100%;
  }

  /* Set by placeMenu when there is not enough room below the button. */
  .menu:global([data-side="above"]) {
    top: auto;
    bottom: 100%;
  }

  .menu button {
    width: 100%;
    min-height: var(--target);
    padding: var(--space-2) var(--space-3);
    border: none;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--color-text);
    text-align: left;
    white-space: normal;
    overflow-wrap: anywhere;
    cursor: pointer;
  }

  .menu button:hover,
  .menu button:focus-visible {
    background: var(--color-frame);
  }

  .failure {
    grid-column: 1 / -1;
    margin: 0 0 var(--space-2) var(--space-2);
    color: var(--color-danger-text);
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
