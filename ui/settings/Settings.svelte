<!-- Settings in the main area (package L, ADR 0024, 0048, 0065; design study "Bibliothek",
     variant 4): visible only "Darstellung" with language and colour scheme, the rest under
     "Erweitert", collapsed at first. A choice calls `update_settings` with both fields;
     calls run one after another and the last choice wins in display and settings; a
     change made elsewhere (`settings_changed`) moves the options. There is no switch for
     the answer level: only the level button in the chat changes it (ADR 0064, 0065). -->
<script lang="ts">
  import { onMount } from "svelte";
  import {
    backend,
    type ColorScheme,
    type Settings as AppSettings,
    type SettingsChange,
    type UiLanguage,
  } from "$api";
  import { Icon, t } from "$shell";
  import Action from "./Action.svelte";
  import Advanced from "./Advanced.svelte";
  import { subscribe } from "./subscribe";

  const LANGUAGES: UiLanguage[] = ["de", "en"];
  const SCHEMES: ColorScheme[] = ["system", "light", "dark"];

  let settings = $state<AppSettings | null>(null);
  let loadFailed = $state(false);
  /** The last choice while calls are on their way; afterwards the settings decide. */
  let chosen = $state<SettingsChange | null>(null);
  let failed = $state(false);
  let advanced = $state(false);
  let pending = 0;
  let queue: Promise<unknown> = Promise.resolve();

  const shown = $derived(
    chosen ??
      (settings
        ? { ui_language: settings.ui_language, color_scheme: settings.color_scheme }
        : null),
  );

  async function load() {
    loadFailed = false;
    try {
      settings = await backend.api.get_settings();
    } catch {
      loadFailed = true;
    }
  }

  onMount(() => {
    void load();
    return subscribe({
      settings_changed: (next) => {
        settings = next;
      },
    });
  });

  /** Writes language and colour scheme together; the other field from the current state. */
  function choose(change: Partial<SettingsChange>) {
    if (!shown) return;
    const next = { ...shown, ...change };
    chosen = next;
    failed = false;
    pending += 1;
    const call = queue.then(() => backend.api.update_settings(next));
    queue = call.catch(() => {});
    call
      .then(
        (result) => {
          settings = result;
        },
        () => {
          failed = true;
        },
      )
      .finally(() => {
        pending -= 1;
        if (pending === 0) chosen = null;
      });
  }
</script>

<h1>{t("settings.title")}</h1>

<section class="block" aria-labelledby="appearance-heading">
  <h2 id="appearance-heading">{t("settings.appearance.heading")}</h2>
  {#if shown}
    <fieldset>
      <legend>{t("settings.appearance.language")}</legend>
      {#each LANGUAGES as language (language)}
        <label>
          <input
            type="radio"
            name="ui-language"
            value={language}
            checked={shown.ui_language === language}
            onchange={() => choose({ ui_language: language })}
          />
          <span lang={language}>{t(`settings.appearance.${language}`)}</span>
        </label>
      {/each}
    </fieldset>
    <fieldset>
      <legend>{t("settings.appearance.colorScheme")}</legend>
      {#each SCHEMES as scheme (scheme)}
        <label>
          <input
            type="radio"
            name="color-scheme"
            value={scheme}
            checked={shown.color_scheme === scheme}
            onchange={() => choose({ color_scheme: scheme })}
          />
          <span>{t(`settings.appearance.${scheme}`)}</span>
        </label>
      {/each}
    </fieldset>
    {#if failed}<p>{t("settings.appearance.failed")}</p>{/if}
  {:else if loadFailed}
    <p>{t("settings.loadFailed")}</p>
    <div><Action onclick={load}>{t("settings.reload")}</Action></div>
  {:else}
    <p>{t("settings.loading")}</p>
  {/if}
</section>

<section class="block">
  <h2>
    <button
      type="button"
      class="expander"
      aria-expanded={advanced}
      aria-controls="settings-advanced"
      onclick={() => (advanced = !advanced)}
    >
      <Icon name={advanced ? "down" : "next"} />
      {t("settings.advanced.toggle")}
    </button>
  </h2>
  <div id="settings-advanced" hidden={!advanced}>
    {#if advanced}<Advanced />{/if}
  </div>
</section>

<style>
  .block {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    margin-top: var(--space-6);
    min-width: 0;
  }

  h2 {
    margin: 0;
    font-size: var(--text-ui-md);
    line-height: var(--leading-ui-md);
  }

  p {
    margin: 0;
  }

  fieldset {
    margin: 0;
    padding: 0;
    border: none;
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-4);
  }

  legend {
    width: 100%;
    padding: 0;
    margin-bottom: var(--space-1);
    font-weight: 600;
  }

  label {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--target);
    min-width: var(--target);
    padding-right: var(--space-2);
    cursor: pointer;
  }

  input {
    width: var(--space-5);
    height: var(--space-5);
    margin: 0;
    accent-color: var(--color-accent);
    cursor: pointer;
  }

  .expander {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--target);
    min-width: var(--target);
    padding: 0 var(--space-2) 0 0;
    border: none;
    background: transparent;
    color: inherit;
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }

  .expander :global(svg) {
    flex: none;
  }

  #settings-advanced[hidden] {
    display: none;
  }
</style>
