<!-- The source number at a marked box or element (M10): filled for a cited passage,
     outlined for one only found (ADR 0046). Same number as the marker in the answer. -->
<script lang="ts">
  import { t, type EvidenceKind } from "$shell";

  interface Props {
    number: number;
    kind: EvidenceKind | null;
  }

  let { number, kind }: Props = $props();
</script>

<span
  class="number"
  class:found={kind === "found"}
  role="img"
  aria-label={t("viewer.marginLabel", { number })}>{number}</span
>

<style>
  .number {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: var(--space-6);
    height: var(--space-6);
    padding: 0 var(--space-1);
    border-radius: var(--radius-control);
    background: var(--color-accent);
    color: var(--color-on-accent);
    /* Dark scheme: the light ink line keeps the filled number at 3:1 to the surface
       (ADR 0038, consequences). */
    border: 1px solid var(--color-accent-text);
    font-family: var(--font-ui);
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    font-weight: 700;
    font-style: normal;
  }

  .found {
    background: transparent;
    color: var(--color-accent-text);
    border: 1px dashed var(--color-accent-text);
  }
</style>
