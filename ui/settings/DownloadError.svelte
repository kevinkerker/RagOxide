<!-- A failed download or take-over of a level (L22, ADR 0049, 0077, 0079, 0167): per
     category the cause, what stays, what to do and the technical text behind "Details".
     A damaged file after an offline package offers another folder or the download, never
     the same package again, so there is no loop. Actions to download only for the base
     equipment: download, pause and errors of a higher level belong to the chat (package K). -->
<script lang="ts">
  import { backend, type AnswerLevel, type ApiError } from "$api";
  import { Icon, setup, t } from "$shell";
  import Action from "./Action.svelte";
  import Details from "./Details.svelte";
  import { choosePackage, download, packageBusy, wayOf, type Place } from "./flow.svelte";
  import { gigabytes } from "./format";

  interface Props {
    level: AnswerLevel;
    error: ApiError;
    /** Where "Offline-Paket wählen …" or "Anderen Ordner wählen …" chooses a package. */
    place: Place;
    /** Shown where a package was chosen: always offers another folder. */
    fromPackage?: boolean;
  }

  let { level, error, place, fromPackage = false }: Props = $props();

  const viaPackage = $derived(fromPackage || wayOf(level) === "package");
  const fast = $derived(level === "fast");
  const current = $derived(setup.level(level));
  const lacking = $derived(
    Math.max(0, (current?.download_bytes ?? 0) - (setup.state?.storage.free_bytes ?? 0)),
  );
  const busy = $derived(packageBusy(place) || setup.level("fast")?.downloading === true);
  const heading = $props.id();
  let revealFailed = $state(false);

  /** The sentence for the category; a damaged file after a package has its own. */
  const text = $derived.by(() => {
    switch (error.kind) {
      case "network":
      case "storage_full":
      case "model":
        return t(`settings.error.${error.kind}`);
      case "checksum_mismatch":
        return t(
          viaPackage ? "settings.error.checksumPackage" : "settings.error.checksum_mismatch",
        );
      default:
        return `${t(`settings.error.kind.${error.kind}`)} ${t("settings.error.general")}`;
    }
  });

  /** The way to provide the base equipment again, by category. */
  const again = $derived.by(() => {
    if (!fast || error.kind === "model") return null;
    if (error.kind === "network" || error.kind === "storage_full") return "settings.models.resume";
    if (error.kind === "checksum_mismatch") {
      return viaPackage ? "settings.error.fromNetwork" : "settings.error.reload";
    }
    return "settings.error.retry";
  });

  async function reveal() {
    revealFailed = false;
    try {
      await backend.api.reveal_model_folder();
    } catch {
      revealFailed = true;
    }
  }
</script>

<section class="card" aria-labelledby={heading}>
  <h3 id={heading}>
    <Icon name="error" />{t(
      viaPackage ? "settings.error.headingPackage" : "settings.error.heading",
    )}
  </h3>
  <p>{text}</p>
  {#if error.kind === "storage_full" && lacking > 0}
    <p>
      {t(
        (current?.unknown_sizes ?? 0) > 0
          ? "settings.error.storageLackingAtLeast"
          : "settings.error.storageLacking",
        { lacking: gigabytes(lacking) },
      )}
    </p>
  {/if}
  {#if again || viaPackage || error.kind === "storage_full" || (fast && error.kind === "model")}
    <div class="actions">
      {#if again}
        <Action primary disabled={busy} onclick={download}>{t(again)}</Action>
      {/if}
      {#if error.kind === "storage_full"}
        <Action onclick={reveal}>{t("settings.models.reveal")}</Action>
      {/if}
      {#if viaPackage}
        <Action disabled={busy} onclick={() => choosePackage(place)}
          >{t("settings.package.chooseOther")}</Action
        >
      {:else if fast && (error.kind === "network" || error.kind === "model")}
        <Action
          primary={error.kind === "model"}
          disabled={busy}
          onclick={() => choosePackage(place)}>{t("settings.package.choose")}</Action
        >
      {/if}
    </div>
  {/if}
  {#if revealFailed}<p>{t("settings.models.revealFailed")}</p>{/if}
  <Details text={error.message} />
</section>

<style>
  .card {
    min-width: 0;
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--color-danger-text);
    border-radius: var(--radius-surface);
    background: var(--color-danger);
    color: var(--color-danger-text);
    overflow-wrap: anywhere;
  }

  h3 {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: 0;
    font-size: var(--text-ui-md);
    line-height: var(--leading-ui-md);
  }

  h3 :global(svg) {
    flex: none;
  }

  p {
    margin: var(--space-2) 0 0;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-top: var(--space-3);
  }
</style>
