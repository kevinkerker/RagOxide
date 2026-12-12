<!-- A section of the left column that collapses (L10): the heading is a button with
     `aria-expanded`; actions of the section stand next to it, notes stay visible above
     the collapsible part. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { Icon } from "$shell";

  interface Props {
    title: string;
    open: boolean;
    /** Buttons next to the heading, e.g. "Ordner anmelden", "Erneut versuchen". */
    actions?: Snippet;
    /** Shown above the collapsible part, also when it is collapsed. */
    notes?: Snippet;
    children: Snippet;
  }

  let { title, open = $bindable(), actions, notes, children }: Props = $props();
  const id = $props.id();
</script>

<section class="panel" aria-labelledby="{id}-title">
  <div class="head">
    <h2 id="{id}-title">
      <button
        type="button"
        class="toggle"
        aria-expanded={open}
        aria-controls="{id}-body"
        onclick={() => (open = !open)}
      >
        <Icon name={open ? "down" : "next"} />
        <span>{title}</span>
      </button>
    </h2>
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </div>
  {#if notes}{@render notes()}{/if}
  <div id="{id}-body" class="body" hidden={!open}>{@render children()}</div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  h2 {
    margin: 0;
    min-width: 0;
    font-size: var(--text-ui-md);
    line-height: var(--leading-ui-md);
  }

  .toggle {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--target);
    min-width: var(--target);
    padding: 0 var(--space-2) 0 0;
    border: none;
    border-radius: var(--radius-control);
    background: transparent;
    color: inherit;
    font: inherit;
    font-weight: 600;
    text-align: left;
    overflow-wrap: anywhere;
    cursor: pointer;
  }

  .toggle :global(svg) {
    flex: none;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .body {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  .body[hidden] {
    display: none;
  }
</style>
