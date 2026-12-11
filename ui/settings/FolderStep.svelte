<!-- Step 3 of the setup, "Erster Ordner" (L24, ADR 0036, 0048): "Ordner anmelden" through
     the folder dialog, the registered folders with their state from `get_scope` and
     `scope_changed`, also while the models download, and "Fertig, zur Bibliothek" once the
     user agreed to the models, also without a folder (definition "Fertig"). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { backend, isApiError, type ApiError, type LibraryScope } from "$api";
  import { navigate, setup, t } from "$shell";
  import Action from "./Action.svelte";
  import Details from "./Details.svelte";
  import Glyph from "./Glyph.svelte";
  import { consentGiven } from "./flow.svelte";
  import { subscribe } from "./subscribe";

  let scope = $state<LibraryScope | null>(null);
  let failure = $state<ApiError | null>(null);
  let adding = $state(false);
  // A plain value: `consentGiven()` reads the download, which changes at every event.
  const consent = $derived(consentGiven());

  async function load() {
    try {
      scope = await backend.api.get_scope();
    } catch {
      // Keeps the list it has; the next change loads it again.
    }
  }

  onMount(() => {
    void load();
    return subscribe({ scope_changed: () => void load(), settings_changed: () => void load() });
  });

  /** "Ordner anmelden": the dialog for `watch`, then `add_folder`; a closed dialog does nothing. */
  async function add() {
    if (adding) return;
    adding = true;
    failure = null;
    try {
      const path = await backend.api.pick_folder({ purpose: "watch", start: null });
      if (path !== null) scope = await backend.api.add_folder({ path });
    } catch (error) {
      failure = isApiError(error) ? error : { kind: "io", message: String(error) };
    } finally {
      adding = false;
    }
  }

  function finish() {
    setup.complete();
    navigate("library");
  }
</script>

<section class="step" aria-labelledby="setup-folder">
  <h2 id="setup-folder" class="step-heading" tabindex="-1">{t("settings.folder.heading")}</h2>
  <p>{t("settings.folder.intro")}</p>
  <div class="actions">
    <Action disabled={adding} onclick={add}>{t("settings.folder.add")}</Action>
  </div>
  {#if failure}
    <div class="failure">
      <p>{t("settings.folder.addFailed")}</p>
      <Details text={failure.message} />
    </div>
  {/if}
  {#if scope && scope.folders.length > 0}
    <ul class="folders" aria-label={t("settings.folder.listLabel")}>
      {#each scope.folders as folder (folder.path)}
        <li>
          <span class="path">{folder.path}</span>
          <span class="state">
            <Glyph name={folder.status.type === "available" ? "done" : "open"} />
            {t(`settings.folder.${folder.status.type}`)}
          </span>
        </li>
      {/each}
    </ul>
  {:else if scope}
    <p class="muted">{t("settings.folder.none")}</p>
  {/if}
  {#if consent}
    <p class="muted">{t("settings.folder.finishHint")}</p>
    <div class="actions">
      <Action primary onclick={finish}>{t("settings.finish")}</Action>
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

  .muted {
    color: var(--color-text-muted);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .failure {
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--color-danger-text);
    border-radius: var(--radius-surface);
    background: var(--color-danger);
    color: var(--color-danger-text);
  }

  .folders {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--color-hairline);
    border-radius: var(--radius-surface);
    background: var(--color-sheet);
  }

  .folders li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-1) var(--space-3);
    padding: var(--space-2) var(--space-4);
    border-bottom: 1px solid var(--color-hairline);
  }

  .folders li:last-child {
    border-bottom: none;
  }

  .path {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .state {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
  }

  .state :global(svg) {
    flex: none;
  }
</style>
