<!-- Step 2 of the setup, "Modelle" (L19 to L23, ADR 0036, 0049, 0058, 0179). Before the
     consent: the models of the base equipment in providing order with role and size, the
     download size, model folder and free space, "<Größe> herunterladen" and "Offline-Paket
     wählen …"; nothing loads before the click. With too little space for a size that is
     fully known the download is locked; with an unknown size it only warns. After the
     consent: the progress exactly as `setup.level("fast").progress`, the state of each
     model, "Anhalten" and "Fortsetzen", or the error with its way out. -->
<script lang="ts">
  import { backend, type ModelEntry } from "$api";
  import { Icon, setup, t } from "$shell";
  import Action from "./Action.svelte";
  import DownloadError from "./DownloadError.svelte";
  import Glyph from "./Glyph.svelte";
  import OfflinePackage from "./OfflinePackage.svelte";
  import { consentGiven, download, packageRun } from "./flow.svelte";
  import { gigabytes, percent, sizeText } from "./format";

  // `setup.level("fast")` is a new object at every `model_progress`; the page reads plain
  // values from it, so a part of the page updates only when what it shows changes.
  const info = $derived(setup.state);
  const fast = $derived(setup.level("fast"));
  const downloading = $derived(fast?.downloading === true);
  const shown = $derived(fast?.progress ? percent(fast.progress.fraction) : null);
  const pausedAt = $derived(fast?.paused ? percent(fast.paused.fraction) : null);
  const error = $derived(fast?.error ?? null);
  const consent = $derived(consentGiven());
  const ready = $derived(info?.models_ready === true);
  const free = $derived(info?.storage.free_bytes ?? 0);
  const size = $derived(info?.download_bytes ?? 0);
  const unknown = $derived(info?.unknown_sizes ?? 0);
  const tooLittle = $derived(free < size);
  /** All sizes known and too little space: no download that must fail (ADR 0179). */
  const blocked = $derived(tooLittle && unknown === 0);
  /** The package block shows a failed take-over of the base equipment itself. */
  const errorInPackage = $derived.by(() => {
    const run = packageRun("setup");
    return run?.phase === "failed" && run.level === "fast";
  });
  let revealFailed = $state(false);

  /** Files still missing; changes only with a new `setup_state`. */
  const missing = $derived(new Set((info?.missing ?? []).map((m) => `${m.model_id}/${m.file}`)));
  /** Models with a file that is arriving, as one string: changes only when that set does. */
  const arriving = $derived.by(() => {
    if (!downloading) return "";
    const ids: string[] = [];
    for (const file of setup.downloadFiles) {
      const id = file.key.slice(0, file.key.indexOf("/"));
      if (file.doneBytes > 0 && !ids.includes(id)) ids.push(id);
    }
    return ids.sort().join("\n");
  });
  /** "bereit" once nothing of a model is missing, "lädt" while its files arrive, else "wartet". */
  const states = $derived.by(() => {
    const loading = new Set(arriving.split("\n"));
    return new Map(
      (info?.models ?? []).map((model) => {
        const keys = model.files.map((f) => `${model.id}/${f.path}`);
        const now = keys.every((k) => !missing.has(k))
          ? "ready"
          : loading.has(model.id)
            ? "loading"
            : "waiting";
        return [model.id, now] as const;
      }),
    );
  });

  function modelSize(model: ModelEntry): string {
    const known = model.files.reduce((sum, f) => sum + (f.size_bytes ?? 0), 0);
    return sizeText(known, model.files.filter((f) => f.size_bytes === null).length);
  }

  async function reveal() {
    revealFailed = false;
    try {
      await backend.api.reveal_model_folder();
    } catch {
      revealFailed = true;
    }
  }
</script>

<section class="step" aria-labelledby="setup-models">
  <h2 id="setup-models" class="step-heading" tabindex="-1">{t("settings.models.heading")}</h2>
  {#if consent}
    {#if ready}
      <p class="ready"><Glyph name="done" />{t("settings.ready")}</p>
    {:else if downloading}
      {#if shown !== null}
        <p>{t("settings.models.progress", { percent: shown })}</p>
        <div
          class="bar"
          role="progressbar"
          aria-label={t("settings.models.progressLabel")}
          aria-valuemin="0"
          aria-valuemax="100"
          aria-valuenow={shown}
        >
          <span style:width="{shown}%"></span>
        </div>
      {:else}
        <p>{t("settings.package.runningNoProgress")}</p>
      {/if}
      <div class="actions">
        <Action onclick={() => setup.cancelProvide("fast")}>{t("settings.models.pause")}</Action>
      </div>
    {:else if pausedAt !== null}
      <p>{t("settings.models.paused", { percent: pausedAt })}</p>
      <div class="actions">
        <Action primary onclick={download}>{t("settings.models.resume")}</Action>
      </div>
    {:else if error && !errorInPackage}
      <DownloadError level="fast" {error} place="setup" />
    {/if}
  {:else}
    <p>{t("settings.models.intro")}</p>
  {/if}

  <ul class="models" aria-label={t("settings.models.listLabel")}>
    {#each info?.models ?? [] as model (model.id)}
      {@const now = states.get(model.id) ?? "waiting"}
      <li>
        <span class="role">{t(`settings.models.role.${model.role}`)}</span>
        <span class="name">{model.name}</span>
        <span class="size">{modelSize(model)}</span>
        {#if consent}
          <span class="state"
            ><Glyph name={now === "ready" ? "done" : now === "loading" ? "current" : "open"} />{t(
              `settings.models.state.${now}`,
            )}</span
          >
        {/if}
      </li>
    {/each}
  </ul>

  {#if !consent}
    <p>{t("settings.models.size", { size: sizeText(size, unknown) })}</p>
    <p class="path">{t("settings.models.folder", { folder: info?.storage.dir ?? "" })}</p>
    <p>{t("settings.models.free", { free: gigabytes(free) })}</p>
    {#if tooLittle}
      <section class="warning" aria-labelledby="setup-space">
        <h3 id="setup-space"><Icon name="warning" />{t("settings.models.spaceHeading")}</h3>
        <p>
          {t(blocked ? "settings.models.blocked" : "settings.models.tooLittle", {
            lacking: gigabytes(size - free),
          })}
        </p>
        <div class="actions">
          <Action onclick={reveal}>{t("settings.models.reveal")}</Action>
        </div>
        {#if revealFailed}<p>{t("settings.models.revealFailed")}</p>{/if}
      </section>
    {/if}
    <div class="actions">
      <Action
        primary
        disabled={blocked || downloading}
        onclick={() => {
          if (!blocked) void download();
        }}>{t("settings.download", { size: gigabytes(size) })}</Action
      >
    </div>
    <p>{t("settings.models.orPackage")}</p>
  {/if}
  <OfflinePackage place="setup" />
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

  .ready,
  .state {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
  }

  .ready :global(svg),
  .state :global(svg) {
    flex: none;
  }

  .ready {
    color: var(--color-success-text);
    font-weight: 600;
  }

  .models {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--color-hairline);
    border-radius: var(--radius-surface);
    background: var(--color-sheet);
  }

  .models li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    column-gap: var(--space-3);
    padding: var(--space-2) var(--space-4);
    border-bottom: 1px solid var(--color-hairline);
  }

  .models li:last-child {
    border-bottom: none;
  }

  .role {
    font-weight: 600;
  }

  .name {
    grid-column: 1;
    color: var(--color-text-muted);
    font-size: var(--text-ui-sm);
    line-height: var(--leading-ui-sm);
  }

  .size {
    grid-column: 2;
    grid-row: 1;
    text-align: right;
  }

  .state {
    grid-column: 2;
    grid-row: 2;
    justify-self: end;
  }

  .path {
    overflow-wrap: anywhere;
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

  .warning .actions {
    margin-top: var(--space-2);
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
</style>
