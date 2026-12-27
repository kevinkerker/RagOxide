<!-- One watched folder in the left column (L05 to L07): full path, its documents, its state
     with word and sign ("Noch nicht geprüft", up to date, "Liest ein: x von y Dateien"
     with a bar whose room stays when it is not reading (ADR 0331), or unreachable as a
     warning card with "Erneut prüfen"). "Unterordner ausschließen …" through the folder
     dialog; "Abmelden" asks inside the card, not as a dialog, names what disappears and
     keeps the focus on the safe choice. -->
<script lang="ts">
  import { tick } from "svelte";
  import {
    backend,
    isApiError,
    newOperationId,
    type ApiError,
    type LibraryScope,
    type WatchedFolder,
  } from "$api";
  import { Icon, t } from "$shell";
  import Action from "./Action.svelte";
  import Details from "./Details.svelte";
  import Glyph from "./Glyph.svelte";

  interface Props {
    folder: WatchedFolder;
    /** Documents in the folder, nested folders included. */
    count: number;
    /** Documents that disappear when it is deregistered. */
    removeCount: number;
    /** Files of this folder in the running synchronisation, `null` if it reports none. */
    reading: { completed: number; total: number } | null;
    /** The scope after a change made here. */
    onscope: (scope: LibraryScope) => void;
    /** The folder was deregistered; the caller moves the focus. */
    onremoved: (scope: LibraryScope) => void;
    /** A synchronisation started here ended. */
    onsynced: () => void;
  }

  let { folder, count, removeCount, reading, onscope, onremoved, onsynced }: Props = $props();

  let confirming = $state(false);
  let busy = $state(false);
  let failure = $state<{ text: string; error: ApiError } | null>(null);
  let keep = $state<HTMLButtonElement>();
  let removeButton = $state<HTMLButtonElement>();
  const heading = $props.id();
  // A check that was cancelled is no failure (L29): the folder counts as not checked yet.
  const unavailable = $derived(
    folder.status.type === "unavailable" && folder.status.kind !== "cancelled"
      ? folder.status
      : null,
  );
  const unknown = $derived(
    folder.status.type === "unknown" || (folder.status.type === "unavailable" && !unavailable),
  );

  function failed(text: string, error: unknown) {
    failure = { text, error: isApiError(error) ? error : { kind: "io", message: String(error) } };
  }

  async function ask() {
    failure = null;
    confirming = true;
    await tick();
    keep?.focus();
  }

  async function stay() {
    confirming = false;
    await tick();
    removeButton?.focus();
  }

  async function remove() {
    if (busy) return;
    busy = true;
    try {
      onremoved(await backend.api.remove_folder({ path: folder.path }));
    } catch (error) {
      confirming = false;
      failed(t("library.folders.removeFailed"), error);
    } finally {
      busy = false;
    }
  }

  /** "Unterordner ausschließen …": the dialog for `exclude`, opened in this folder. */
  async function excludeSubfolder() {
    if (busy) return;
    busy = true;
    failure = null;
    try {
      const path = await backend.api.pick_folder({ purpose: "exclude", start: folder.path });
      if (path !== null) onscope(await backend.api.exclude({ path }));
    } catch (error) {
      failed(t("library.folders.excludeFailed"), error);
    } finally {
      busy = false;
    }
  }

  /** "Erneut prüfen": a synchronisation that compares size and time. */
  async function check() {
    if (busy) return;
    busy = true;
    failure = null;
    try {
      await backend.api.sync({ op: newOperationId(), mode: "normal" });
    } catch (error) {
      if (!isApiError(error) || error.kind !== "cancelled") {
        failed(t("library.folders.checkFailed"), error);
      }
    } finally {
      busy = false;
      onsynced();
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (confirming && event.key === "Escape") {
      event.preventDefault();
      void stay();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<article
  class="card"
  class:warning={unavailable !== null}
  class:confirming
  aria-labelledby={heading}
  {onkeydown}
>
  <h3 id={heading} class="path">
    <Icon name={unavailable ? "warning" : "folder"} /><span>{folder.path}</span>
  </h3>
  <p class="meta">{t("library.documentCount", { count })}</p>
  {#if unavailable}
    <p class="state"><strong>{t("library.folders.unavailable")}</strong></p>
    <p>{t("library.folders.unavailableKeep", { count })}</p>
    <p>{t(`library.folders.error.${unavailable.kind}`)}</p>
    <Details text={unavailable.message} />
  {:else if reading}
    {@const text = t("library.folders.reading", {
      completed: reading.completed,
      total: reading.total,
    })}
    <p class="state" title={text}><Glyph name="busy" /><span>{text}</span></p>
    <div
      class="bar"
      role="progressbar"
      aria-label={t("library.folders.readingLabel", { folder: folder.path })}
      aria-valuemin="0"
      aria-valuemax={reading.total}
      aria-valuenow={reading.completed}
      aria-valuetext={text}
    >
      <span style:width="{reading.total > 0 ? (reading.completed / reading.total) * 100 : 0}%"
      ></span>
    </div>
  {:else}
    {#if unknown}
      <p class="state"><Glyph name="pending" /><span>{t("library.folders.unknown")}</span></p>
    {:else}
      <p class="state ok">
        <Glyph name="check" /><span>{t("library.folders.available")}</span>
      </p>
    {/if}
    <!-- The room of the bar, empty and silent: the card keeps its height when reading
         begins or ends (ADR 0331). -->
    <div class="bar rest" aria-hidden="true"></div>
  {/if}

  {#if confirming}
    <div class="question">
      <p><strong>{t("library.folders.removeQuestion", { folder: folder.path })}</strong></p>
      <p>{t("library.folders.removeCount", { count: removeCount })}</p>
      {#if unavailable}<p>{t("library.folders.removeUnavailable")}</p>{/if}
      <div class="actions">
        <Action disabled={busy} onclick={remove}>{t("library.folders.remove")}</Action>
        <Action primary bind:element={keep} onclick={stay}>{t("library.folders.keep")}</Action>
      </div>
    </div>
  {:else}
    <div class="actions">
      {#if unavailable}
        <Action primary disabled={busy} onclick={check}>{t("library.folders.check")}</Action>
      {:else}
        <Action disabled={busy} onclick={excludeSubfolder}
          >{t("library.folders.excludeSubfolder")}</Action
        >
      {/if}
      <Action bind:element={removeButton} disabled={busy} onclick={ask}
        >{t("library.folders.remove")}</Action
      >
    </div>
  {/if}
  {#if failure}
    <div class="failure">
      <p>{failure.text}</p>
      <Details text={failure.error.message} />
    </div>
  {/if}
</article>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--color-hairline);
    border-radius: var(--radius-surface);
    background: var(--color-sheet);
    color: var(--color-text);
    overflow-wrap: anywhere;
  }

  .card.warning {
    border-color: var(--color-warning-text);
    background: var(--color-warning);
    color: var(--color-warning-text);
  }

  .card.confirming {
    border-color: var(--color-danger-text);
  }

  h3 {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    margin: 0;
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
    font-weight: 600;
  }

  h3 :global(svg),
  .state :global(svg) {
    flex: none;
  }

  h3 span {
    min-width: 0;
  }

  p {
    margin: 0;
  }

  .meta {
    color: var(--color-text-muted);
  }

  .warning .meta {
    color: inherit;
  }

  .state {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }

  /* One line in every state: in a narrow column (window of 700 px) a wrap would change the
     card's height when reading begins or ends (ADR 0331). The whole text stays in the
     title and the value of the bar. */
  .state span {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .state.ok {
    color: var(--color-success-text);
  }

  .bar {
    height: var(--progress-height);
    border-radius: var(--radius-mark);
    background: var(--color-track);
    overflow: hidden;
  }

  .bar.rest {
    background: none;
  }

  .bar span {
    display: block;
    height: 100%;
    background: var(--color-accent-text);
  }

  .question {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding-top: var(--space-2);
    border-top: 1px solid var(--color-hairline);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .failure {
    color: var(--color-danger-text);
  }

  .warning .failure {
    color: inherit;
  }
</style>
