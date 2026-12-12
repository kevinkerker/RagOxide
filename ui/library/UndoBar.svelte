<!-- "… ausgeschlossen" with "Rückgängig" after an exclusion (L14, ADR 0051; definition
     "Rückgängig"): ten seconds, longer while the pointer or the focus is in it. A named group;
     the library announces it through its live region that is always there (L35). -->
<script lang="ts" module>
  /** How long the line stays after the pointer and the focus left it. */
  export const UNDO_MS = 10_000;
</script>

<script lang="ts">
  import { onDestroy } from "svelte";
  import { t } from "$shell";
  import Action from "./Action.svelte";

  interface Props {
    text: string;
    /** "Rückgängig". */
    onundo: () => void;
    /** The time is up. */
    onexpire: () => void;
    /** The button, so the caller can put the focus on it. */
    button?: HTMLButtonElement;
  }

  let { text, onundo, onexpire, button = $bindable() }: Props = $props();

  let hovered = false;
  let focused = false;
  let timer: ReturnType<typeof setTimeout> | undefined;

  function restart() {
    clearTimeout(timer);
    timer = hovered || focused ? undefined : setTimeout(onexpire, UNDO_MS);
  }

  restart();
  onDestroy(() => clearTimeout(timer));
</script>

<div
  class="undo"
  role="group"
  aria-label={t("library.undo.label")}
  onpointerenter={() => ((hovered = true), restart())}
  onpointerleave={() => ((hovered = false), restart())}
  onfocusin={() => ((focused = true), restart())}
  onfocusout={(event) => {
    if (!(event.currentTarget as HTMLElement).contains(event.relatedTarget as Node | null)) {
      focused = false;
      restart();
    }
  }}
>
  <p>{text}</p>
  <Action bind:element={button} onclick={onundo}>{t("library.undo.button")}</Action>
</div>

<style>
  .undo {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2) var(--space-3);
    padding: var(--space-2) var(--space-2) var(--space-2) var(--space-4);
    border: 1px solid var(--color-field);
    border-radius: var(--radius-surface);
    background: var(--color-sheet);
    color: var(--color-text);
    overflow-wrap: anywhere;
  }

  p {
    flex: 1 1 auto;
    min-width: 0;
    margin: 0;
  }
</style>
