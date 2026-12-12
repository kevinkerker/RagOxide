<!-- The technical text behind "Details" (ADR 0048), in the fixed-width font of the shell
     and wrapping, so long paths and messages stay readable. -->
<script lang="ts">
  import { t } from "$shell";

  interface Props {
    /** Technical text from the backend, shown as text, never as HTML. */
    text: string;
  }

  let { text }: Props = $props();
  let open = $state(false);
  const id = $props.id();
</script>

<div class="details">
  <button
    type="button"
    class="toggle"
    aria-expanded={open}
    aria-controls={id}
    onclick={() => (open = !open)}>{t("settings.details")}</button
  >
  <p {id} class="technical" hidden={!open}>{text}</p>
</div>

<style>
  .details {
    min-width: 0;
  }

  .toggle {
    min-height: var(--target);
    min-width: var(--target);
    padding: 0 var(--space-2);
    margin-left: calc(-1 * var(--space-2));
    border: none;
    border-radius: var(--radius-control);
    background: transparent;
    color: inherit;
    text-decoration: underline;
    cursor: pointer;
  }

  .technical {
    margin: 0;
    font-family: var(--font-mono);
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .technical[hidden] {
    display: none;
  }
</style>
