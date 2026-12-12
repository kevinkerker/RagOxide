<!-- First-run setup in the main area of the frame (package L, ADR 0036, 0048; design study
     "Bibliothek", variant 4): three steps as tiles on top ("Rechner", "Modelle", "Erster
     Ordner"). The visible step is the one reported to the shell (`setup.step`), so leaving
     and coming back shows the same step; download, pause and error come from the shell.
     After the consent, step 3 stands next to the download (definition "Schritte der
     Einrichtung"). -->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { SETUP_STEPS, setup, t } from "$shell";
  import ComputerStep from "./ComputerStep.svelte";
  import FolderStep from "./FolderStep.svelte";
  import Glyph from "./Glyph.svelte";
  import ModelsStep from "./ModelsStep.svelte";
  import { consentGiven } from "./flow.svelte";

  const NAMES = ["settings.steps.computer", "settings.steps.models", "settings.steps.folder"];

  let content = $state<HTMLElement>();
  const loaded = $derived(setup.state !== null);
  const step = $derived(setup.step);
  const consent = $derived(consentGiven());
  const ready = $derived(setup.state?.models_ready === true);
  const fast = $derived(setup.level("fast"));

  /** State of a tile: done, current (the work of that step runs or it is on display), open. */
  function stateOf(n: number): "done" | "current" | "open" {
    if (n === 1) return consent || step > 1 ? "done" : "current";
    if (n === 2) return ready ? "done" : step === 2 || consent ? "current" : "open";
    return step === 3 || consent ? "current" : "open";
  }

  /** Steps the user can go to: back always, step 2 once step 1 is passed, 3 after the consent. */
  function reachable(n: number): boolean {
    return n === 1 || (n === 2 && (step >= 2 || consent)) || (n === 3 && consent);
  }

  /** Shows step `n` and puts the focus on its heading. */
  async function show(n: number) {
    setup.reportStep(n);
    await tick();
    content?.querySelector<HTMLElement>(".step-heading")?.focus();
  }

  /** A tile: only to a step that can be reached. */
  function go(n: number) {
    if (reachable(n)) void show(n);
  }

  // Step 3 once the user agreed or the base equipment is ready; a step chosen afterwards
  // stays, also after leaving and coming back.
  let seenConsent: boolean | null = null;
  let seenReady = false;
  $effect(() => {
    const now = { loaded, consent, ready };
    untrack(() => {
      if (!now.loaded) return;
      if (seenConsent === null) {
        if (now.consent && setup.step === 1) setup.reportStep(3);
      } else if ((now.consent && !seenConsent) || (now.ready && !seenReady)) {
        setup.reportStep(3);
      }
      seenConsent = now.consent;
      seenReady = now.ready;
    });
  });

  /** State changes for a screen reader, not every step of the progress (L35). */
  const announcement = $derived.by(() => {
    if (!consent) return "";
    if (ready) return t("settings.models.announce.ready");
    if (fast?.downloading) return t("settings.models.announce.started");
    if (fast?.paused) return t("settings.models.announce.paused");
    if (fast?.error) return t("settings.models.announce.failed");
    return "";
  });
</script>

<h1>{t("settings.setupTitle")}</h1>
<ol class="tiles" aria-label={t("settings.steps.label")}>
  {#each NAMES as name, i (name)}
    {@const n = i + 1}
    {@const now = stateOf(n)}
    <li>
      <button
        type="button"
        class="tile {now}"
        aria-current={step === n ? "step" : undefined}
        aria-disabled={reachable(n) ? undefined : "true"}
        onclick={() => go(n)}
      >
        <span class="number">{t("settings.steps.number", { step: n })}</span>
        <span class="name">{t(name)}</span>
        <span class="state"><Glyph name={now} />{t(`settings.steps.${now}`)}</span>
      </button>
    </li>
  {/each}
</ol>
<p class="visually-hidden" role="status">{announcement}</p>

<div class="content" bind:this={content}>
  {#if !loaded}
    <p>{t("settings.loading")}</p>
  {:else if step === 1}
    <ComputerStep onnext={() => show(2)} />
  {:else}
    <ModelsStep />
    {#if step >= SETUP_STEPS}
      <FolderStep />
    {/if}
  {/if}
</div>

<style>
  .tiles {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-2);
    margin: var(--space-4) 0;
    padding: 0;
    list-style: none;
  }

  .tile {
    width: 100%;
    height: 100%;
    min-height: var(--target);
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-half);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--color-field);
    border-radius: var(--radius-surface);
    background: var(--color-sheet);
    color: var(--color-text);
    text-align: left;
    overflow-wrap: anywhere;
    cursor: pointer;
  }

  .tile[aria-current="step"] {
    border-color: var(--color-accent-text);
    box-shadow: inset 0 0 0 1px var(--color-accent-text);
  }

  .tile[aria-disabled="true"] {
    cursor: default;
  }

  .number,
  .state {
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
    color: var(--color-text-muted);
  }

  .name {
    font-weight: 600;
  }

  .state {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
  }

  .state :global(svg) {
    flex: none;
  }

  .done .state {
    color: var(--color-success-text);
  }

  .content {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }

  .content p {
    margin: 0;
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
