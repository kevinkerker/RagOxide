<!-- "Erweitert" of the settings (L27, ADR 0048, 0053, 0065, 0072, 0076, 0080, 0180): the
     hardware rating for display only, the levels of the answer model with their state
     (no button to load or delete; only the level button in the chat changes a level),
     model folder and free space, "Offline-Paket wählen …" and "Integrität prüfen". -->
<script lang="ts">
  import { backend, type LevelState } from "$api";
  import { setup, t } from "$shell";
  import Action from "./Action.svelte";
  import DownloadError from "./DownloadError.svelte";
  import Integrity from "./Integrity.svelte";
  import OfflinePackage from "./OfflinePackage.svelte";
  import { gigabytes, memoryGigabytes, sizeText } from "./format";

  const info = $derived(setup.state);
  let revealFailed = $state(false);

  function levelText(level: LevelState): string {
    if (!level.offered) return t("settings.advanced.levelNotOffered");
    if (level.ready) return t("settings.advanced.levelReady");
    return t("settings.advanced.levelMissing", {
      size: sizeText(level.download_bytes, level.unknown_sizes),
    });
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

{#if info}
  <div class="advanced">
    <section aria-labelledby="advanced-hardware">
      <h3 id="advanced-hardware">{t("settings.advanced.hardwareHeading")}</h3>
      <p>
        {t("settings.computer.memory", {
          memory: memoryGigabytes(info.hardware.total_ram_bytes),
        })}
      </p>
      <p>
        {t(
          info.tier === "below_minimum"
            ? "settings.advanced.hardwareBelow"
            : "settings.advanced.hardwareSupported",
        )}
      </p>
    </section>

    <section aria-labelledby="advanced-levels">
      <h3 id="advanced-levels">{t("settings.advanced.levelsHeading")}</h3>
      <ul class="levels">
        {#each setup.levels as level (level.level)}
          <li>
            <span class="name">{t(`settings.level.${level.level}`)}</span>
            <span>{levelText(level)}</span>
            {#if level.error}
              <DownloadError level={level.level} error={level.error} place="settings" />
            {/if}
          </li>
        {/each}
      </ul>
    </section>

    <section aria-labelledby="advanced-storage">
      <h3 id="advanced-storage">{t("settings.advanced.storageHeading")}</h3>
      <p class="path">{t("settings.models.folder", { folder: info.storage.dir })}</p>
      <p>{t("settings.models.free", { free: gigabytes(info.storage.free_bytes) })}</p>
      <div class="actions">
        <Action onclick={reveal}>{t("settings.models.reveal")}</Action>
      </div>
      {#if revealFailed}<p>{t("settings.models.revealFailed")}</p>{/if}
    </section>

    <section aria-labelledby="advanced-package">
      <h3 id="advanced-package">{t("settings.advanced.packageHeading")}</h3>
      <p>{t("settings.advanced.packageIntro")}</p>
      <OfflinePackage place="settings" />
    </section>

    <Integrity />
  </div>
{:else}
  <p>{t("settings.loading")}</p>
{/if}

<style>
  .advanced {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    min-width: 0;
    overflow-wrap: anywhere;
  }

  section {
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

  .levels {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--color-hairline);
    border-radius: var(--radius-surface);
    background: var(--color-sheet);
  }

  .levels li {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    padding: var(--space-2) var(--space-4);
    border-bottom: 1px solid var(--color-hairline);
  }

  .levels li:last-child {
    border-bottom: none;
  }

  .name {
    font-weight: 600;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
