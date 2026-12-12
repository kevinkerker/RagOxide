<!-- "Integrität prüfen" (L28, ADR 0053, 0072): one sentence what it does, the own `sync`
     with `full`, its progress from `ingest_progress` with the own operation, "Abbrechen",
     and a summary from the result. No second start while the own check runs. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "$shell";
  import Action from "./Action.svelte";
  import Details from "./Details.svelte";
  import { integrity } from "./flow.svelte";
  import { subscribe } from "./subscribe";

  let progress = $state<{ op: string; completed: number; total: number } | null>(null);

  onMount(() =>
    subscribe({
      ingest_progress: ({ op, event }) => {
        if (op !== null && op === integrity.op) {
          progress = { op, completed: event.completed, total: event.total };
        }
      },
    }),
  );

  const running = $derived(integrity.op !== null);
  const shown = $derived(progress && progress.op === integrity.op ? progress : null);
  const outcome = $derived(integrity.outcome);
  /** The end of the check for a screen reader, also after a cancel or a failure (L35). */
  const announcement = $derived(
    outcome?.type === "done"
      ? t("settings.integrity.announceDone")
      : outcome?.type === "cancelled"
        ? t("settings.integrity.cancelled")
        : outcome?.type === "failed"
          ? t("settings.integrity.failed")
          : "",
  );
</script>

<section class="integrity" aria-labelledby="integrity-heading">
  <h3 id="integrity-heading">{t("settings.integrity.heading")}</h3>
  <p>{t("settings.integrity.intro")}</p>
  <div class="actions">
    <Action disabled={running} onclick={() => integrity.start()}
      >{t("settings.integrity.start")}</Action
    >
    {#if running}
      <Action onclick={() => integrity.cancel()}>{t("settings.integrity.cancel")}</Action>
    {/if}
  </div>
  {#if running}
    {#if shown && shown.total > 0}
      <p>
        {t("settings.integrity.progress", { completed: shown.completed, total: shown.total })}
      </p>
      <div
        class="bar"
        role="progressbar"
        aria-label={t("settings.integrity.progressLabel")}
        aria-valuemin="0"
        aria-valuemax={shown.total}
        aria-valuenow={shown.completed}
      >
        <span style:width="{(shown.completed / shown.total) * 100}%"></span>
      </div>
    {:else}
      <p>{t("settings.integrity.starting")}</p>
    {/if}
  {:else if outcome?.type === "done"}
    <p>
      {t("settings.integrity.summary", { count: outcome.checked, reread: outcome.reread })}
    </p>
  {:else if outcome?.type === "cancelled"}
    <p>{t("settings.integrity.cancelled")}</p>
  {:else if outcome?.type === "failed"}
    <p>{t("settings.integrity.failed")}</p>
    <Details text={outcome.error.message} />
  {/if}
  <p class="visually-hidden" role="status">{announcement}</p>
</section>

<style>
  .integrity {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  h3 {
    margin: 0;
    font-size: var(--text-ui);
    line-height: var(--leading-ui);
  }

  p {
    margin: 0;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .bar {
    height: var(--progress-height);
    border-radius: var(--radius-mark);
    background: var(--color-track);
    overflow: hidden;
  }

  .bar span {
    display: block;
    height: 100%;
    background: var(--color-accent-text);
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
