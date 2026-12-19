<!-- A note of the view as a section with a heading (M54: no role "alert"): text
     recognition, outdated, not reachable, too large, not drawable. The technical text
     sits behind "Details" (F-M18). -->
<script lang="ts">
  import { Icon, t } from "$shell";
  import type { Snippet } from "svelte";

  interface Props {
    title: string;
    tone?: "info" | "warning" | "error";
    /** Technical text (English) behind "Details". */
    details?: string | null;
    children: Snippet;
  }

  let { title, tone = "info", details = null, children }: Props = $props();

  let open = $state(false);
  const id = $props.id();
</script>

<section class="notice {tone}" aria-labelledby="{id}-title">
  <h3 id="{id}-title">
    {#if tone === "warning"}<Icon name="warning" size={18} />{:else if tone === "error"}<Icon
        name="error"
        size={18}
      />{/if}
    <span>{title}</span>
  </h3>
  <div class="text">{@render children()}</div>
  {#if details}
    <button
      type="button"
      class="details"
      aria-expanded={open}
      aria-controls="{id}-details"
      onclick={() => (open = !open)}>{t("viewer.actions.details")}</button
    >
    {#if open}<pre id="{id}-details">{details}</pre>{/if}
  {/if}
</section>

<style>
  .notice {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-control);
    border: 1px solid var(--color-field-on-side);
    background: var(--color-sheet);
    color: var(--color-text);
    min-width: 0;
  }

  .warning {
    background: var(--color-warning);
    color: var(--color-warning-text);
    border-color: var(--color-warning-text);
  }

  .error {
    background: var(--color-danger);
    color: var(--color-danger-text);
    border-color: var(--color-danger-text);
  }

  h3 {
    margin: 0;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
    font-weight: 600;
  }

  .text {
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
    overflow-wrap: anywhere;
  }

  .text :global(p) {
    margin: 0;
  }

  .details {
    align-self: flex-start;
    min-height: var(--target);
    min-width: var(--target);
    padding: 0 var(--space-3);
    border: 1px solid currentColor;
    border-radius: var(--radius-control);
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  pre {
    margin: 0;
    font-family: var(--font-mono);
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
