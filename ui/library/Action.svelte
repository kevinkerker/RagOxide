<!-- A button of the library: at least 44px, the main action filled in ink, the others with
     a line in the field colour; disabled in the muted colours. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    onclick?: () => void;
    disabled?: boolean;
    /** The main action of its place, filled. */
    primary?: boolean;
    /** The button element, e.g. to move the focus to it. */
    element?: HTMLButtonElement;
    describedby?: string;
    children: Snippet;
  }

  let {
    onclick,
    disabled = false,
    primary = false,
    element = $bindable(),
    describedby,
    children,
  }: Props = $props();
</script>

<button
  bind:this={element}
  type="button"
  class:primary
  {disabled}
  aria-describedby={describedby}
  {onclick}>{@render children()}</button
>

<style>
  button {
    min-height: var(--target);
    min-width: var(--target);
    max-width: 100%;
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--color-field);
    border-radius: var(--radius-control);
    background: var(--color-sheet);
    color: var(--color-text);
    text-align: center;
    overflow-wrap: anywhere;
    cursor: pointer;
  }

  .primary {
    border-color: var(--color-accent-text);
    background: var(--color-accent);
    color: var(--color-on-accent);
    font-weight: 600;
  }

  button:disabled {
    border-color: var(--color-field);
    background: var(--color-frame);
    color: var(--color-text-muted);
    cursor: default;
  }
</style>
