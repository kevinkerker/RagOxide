<!-- Step 1 of the setup, "Rechner" (L18, ADR 0050, 0056, 0080): memory and rating. From
     the minimum requirement on it says so and has "Weiter"; below it, a warning card with
     the consequences and, instead of "Weiter", the deliberate choice "Trotzdem mit
     „Schnell“ einrichten". There is no switch that raises the rating. -->
<script lang="ts">
  import { Icon, setup, t } from "$shell";
  import Action from "./Action.svelte";
  import { memoryGigabytes } from "./format";

  interface Props {
    /** Goes on to step 2. */
    onnext: () => void;
  }

  let { onnext }: Props = $props();

  const info = $derived(setup.state);
  const below = $derived(info?.tier === "below_minimum");
</script>

<section class="step" aria-labelledby="setup-computer">
  <h2 id="setup-computer" class="step-heading" tabindex="-1">{t("settings.computer.heading")}</h2>
  <p>
    {t("settings.computer.memory", {
      memory: memoryGigabytes(info?.hardware.total_ram_bytes ?? 0),
    })}
  </p>
  <p>{t(below ? "settings.computer.tierBelow" : "settings.computer.tierSupported")}</p>
  {#if below}
    <section class="warning" aria-labelledby="setup-weak">
      <h3 id="setup-weak"><Icon name="warning" />{t("settings.computer.weakHeading")}</h3>
      <p>{t("settings.computer.weakText")}</p>
      <p>{t("settings.computer.weakNoSwitch")}</p>
    </section>
    <div class="actions">
      <Action primary onclick={onnext}>{t("settings.computer.anyway")}</Action>
    </div>
  {:else}
    <p>{t("settings.computer.supported")}</p>
    <div class="actions">
      <Action primary onclick={onnext}>{t("settings.computer.next")}</Action>
    </div>
  {/if}
</section>

<style>
  .step {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
    overflow-wrap: anywhere;
  }

  h2 {
    margin: 0;
    font-size: var(--text-ui-md);
    line-height: var(--leading-ui-md);
  }

  p {
    margin: 0;
  }

  .warning {
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--color-warning-text);
    border-radius: var(--radius-surface);
    background: var(--color-warning);
    color: var(--color-warning-text);
  }

  .warning h3 {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: 0 0 var(--space-2);
    font-size: var(--text-ui-md);
    line-height: var(--leading-ui-md);
  }

  .warning h3 :global(svg) {
    flex: none;
  }

  .warning p + p {
    margin-top: var(--space-2);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
