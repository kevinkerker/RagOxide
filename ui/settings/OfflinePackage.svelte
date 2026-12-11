<!-- "Offline-Paket wählen …" (L23, ADR 0049, 0076, 0181, 0184) at one place: the button,
     the question before anything would be downloaded, the progress of the copy, and
     afterwards which levels were taken over or which one failed, with its text after L22.
     The run lives in flow.svelte.ts, so it outlasts leaving the page. -->
<script lang="ts">
  import { tick } from "svelte";
  import type { AnswerLevel } from "$api";
  import { setup, t } from "$shell";
  import Action from "./Action.svelte";
  import DownloadError from "./DownloadError.svelte";
  import {
    choosePackage,
    downloadMissing,
    packageBusy,
    packageRun,
    type Place,
  } from "./flow.svelte";
  import { percent, sizeText } from "./format";

  interface Props {
    place: Place;
    /** The button as the main action of its place (filled) or as a second one. */
    primary?: boolean;
  }

  let { place, primary = false }: Props = $props();

  const run = $derived(packageRun(place));
  const names = (levels: AnswerLevel[]) =>
    levels.map((level) => t(`settings.level.${level}`)).join(t("settings.package.listSeparator"));
  /** The percent of the level being copied now, a plain value that changes with the display. */
  const copying = $derived.by(() => {
    if (run?.phase !== "running") return null;
    const level = run.levels.find((l) => setup.level(l)?.downloading);
    const progress = level ? setup.level(level)?.progress : null;
    return progress ? percent(progress.fraction) : null;
  });
  const fast = $derived(setup.level("fast"));
  const described = $props.id();
  let other = $state<HTMLButtonElement>();
  /** The end of a take-over for a screen reader (L35); the region is always there. */
  const announcement = $derived(
    run?.phase === "done"
      ? t("settings.package.announce.done")
      : run?.phase === "failed"
        ? t("settings.package.announce.failed")
        : "",
  );

  // The question opens with the focus on the safe choice, "Anderen Ordner wählen".
  $effect(() => {
    if (run?.phase === "asking") void tick().then(() => other?.focus());
  });
</script>

<div class="package">
  <div class="start">
    <Action
      {primary}
      disabled={packageBusy(place)}
      describedby={run ? described : undefined}
      onclick={() => choosePackage(place)}>{t("settings.package.choose")}</Action
    >
  </div>
  {#if run}
    <div id={described} class="run">
      {#if run.phase === "checking"}
        <p>{t("settings.package.runningNoProgress")}</p>
      {:else if run.phase === "asking"}
        <p class="question">
          {t("settings.package.missingQuestion", {
            size: sizeText(fast?.download_bytes ?? 0, fast?.unknown_sizes ?? 0),
          })}
        </p>
        <p class="muted">{t("settings.package.folder", { folder: run.folder })}</p>
        <div class="actions">
          <Action onclick={() => downloadMissing(place)}
            >{t("settings.package.downloadMissing")}</Action
          >
          <Action primary bind:element={other} onclick={() => choosePackage(place)}
            >{t("settings.package.chooseOtherPlain")}</Action
          >
        </div>
      {:else if run.phase === "running"}
        {#if copying !== null}
          <p>{t("settings.package.running", { percent: copying })}</p>
          <div
            class="bar"
            role="progressbar"
            aria-label={t("settings.package.progressLabel")}
            aria-valuemin="0"
            aria-valuemax="100"
            aria-valuenow={copying}
          >
            <span style:width="{copying}%"></span>
          </div>
        {:else}
          <p>{t("settings.package.runningNoProgress")}</p>
        {/if}
      {:else if run.phase === "done"}
        <p class="muted">{t("settings.package.folder", { folder: run.folder })}</p>
        <p>
          {run.taken.length > 0
            ? t("settings.package.taken", { levels: names(run.taken) })
            : t("settings.package.takenNone")}
        </p>
        {#if run.taken.length > 0 && run.taken.length < run.levels.length}
          <p>
            {t("settings.package.notTaken", {
              levels: names(run.levels.filter((l) => !run.taken.includes(l))),
            })}
          </p>
        {/if}
      {:else if run.phase === "failed"}
        <p class="muted">{t("settings.package.folder", { folder: run.folder })}</p>
        {#if run.taken.length > 0}
          <p>{t("settings.package.taken", { levels: names(run.taken) })}</p>
        {/if}
        {#if run.level}
          <p>{t("settings.package.failed", { level: t(`settings.level.${run.level}`) })}</p>
        {/if}
        <DownloadError level={run.level ?? "fast"} error={run.error} {place} fromPackage />
      {:else if run.phase === "pickFailed"}
        <p>{t("settings.package.pickFailed")}</p>
        <DownloadError level="fast" error={run.error} {place} fromPackage />
      {/if}
    </div>
  {/if}
  <p class="visually-hidden" role="status">{announcement}</p>
</div>

<style>
  .package,
  .run {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .start {
    display: flex;
  }

  p {
    margin: 0;
  }

  .muted {
    color: var(--color-text-muted);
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
