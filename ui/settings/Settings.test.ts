// The settings page (L26 to L28) and the robustness of ui/settings (L03, L29 to L32, L39).
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { expect, test } from "vitest";
import {
  ANSWER_LEVELS,
  backend,
  useBackend,
  type ApiError,
  type ErrorKind,
  type EventName,
  type SettingsChange,
  type SetupState,
} from "$api";
import { i18n, setup } from "$shell";
import Settings from "./Settings.svelte";
import Setup from "./Setup.svelte";
import { fresh, settle, spied } from "./testkit";

async function openAdvanced() {
  const toggle = screen.getByRole("button", { name: "Erweitert" });
  expect(toggle.getAttribute("aria-expanded")).toBe("false");
  await fireEvent.click(toggle);
  expect(toggle.getAttribute("aria-expanded")).toBe("true");
}

test("L26 only „Darstellung“ is visible: language and colour scheme as labelled radio groups", async () => {
  await fresh();
  render(Settings);
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Einstellungen");
  const language = await screen.findByRole("group", { name: "Sprache" });
  const scheme = screen.getByRole("group", { name: "Farbschema" });
  expect(
    within(language)
      .getAllByRole("radio")
      .map((r) => (r as HTMLInputElement).labels?.[0].textContent?.trim()),
  ).toEqual(["Deutsch", "English"]);
  expect(
    within(scheme)
      .getAllByRole("radio")
      .map((r) => (r as HTMLInputElement).labels?.[0].textContent?.trim()),
  ).toEqual(["System", "Hell", "Dunkel"]);
  expect(
    (within(language).getByRole("radio", { name: "Deutsch" }) as HTMLInputElement).checked,
  ).toBe(true);
  expect((within(scheme).getByRole("radio", { name: "System" }) as HTMLInputElement).checked).toBe(
    true,
  );
  // No switch for the answer level; the rest is under "Erweitert", collapsed.
  expect(screen.getAllByRole("radio")).toHaveLength(5);
  expect(screen.queryByText("Schnell")).toBeNull();
  expect(document.getElementById("settings-advanced")?.hidden).toBe(true);
});

test("L26 a choice calls update_settings with both fields and the interface changes at once", async () => {
  const mock = await fresh();
  const calls = spied(mock);
  render(Settings);
  await fireEvent.click(await screen.findByRole("radio", { name: "Dunkel" }));
  await waitFor(() => expect(calls.update_settings).toHaveLength(1));
  expect(calls.update_settings![0]).toEqual({ ui_language: "de", color_scheme: "dark" });
  await fireEvent.click(screen.getByRole("radio", { name: "English" }));
  await waitFor(() => expect(calls.update_settings).toHaveLength(2));
  expect(calls.update_settings![1]).toEqual({ ui_language: "en", color_scheme: "dark" });
  // The shell switches language and colour scheme on settings_changed (browser test).
  expect((await mock.api.get_settings()).ui_language).toBe("en");
});

test("L26 three quick changes: the last one counts in display and settings", async () => {
  const mock = await fresh();
  const changes: SettingsChange[] = [];
  let release = () => {};
  const gate = new Promise<void>((resolve) => (release = resolve));
  spied(mock, {
    // The first call is slow, so the others queue behind it.
    update_settings: async (change) => {
      changes.push(change);
      if (changes.length === 1) await gate;
      return mock.api.update_settings(change);
    },
  });
  render(Settings);
  await fireEvent.click(await screen.findByRole("radio", { name: "Hell" }));
  await fireEvent.click(screen.getByRole("radio", { name: "Dunkel" }));
  await fireEvent.click(screen.getByRole("radio", { name: "System" }));
  expect((screen.getByRole("radio", { name: "System" }) as HTMLInputElement).checked).toBe(true);
  release();
  await waitFor(() => expect(changes).toHaveLength(3));
  await settle();
  expect(changes.map((c) => c.color_scheme)).toEqual(["light", "dark", "system"]);
  expect((await mock.api.get_settings()).color_scheme).toBe("system");
  expect((screen.getByRole("radio", { name: "System" }) as HTMLInputElement).checked).toBe(true);
});

test("L26 a change made elsewhere moves the options (settings_changed)", async () => {
  const mock = await fresh();
  render(Settings);
  await screen.findByRole("radio", { name: "Hell" });
  await mock.api.update_settings({ ui_language: "de", color_scheme: "light" });
  await waitFor(() =>
    expect((screen.getByRole("radio", { name: "Hell" }) as HTMLInputElement).checked).toBe(true),
  );
});

test("L27 „Erweitert“: hardware for display only, the levels with their state, no load or delete", async () => {
  await fresh();
  render(Settings);
  await openAdvanced();
  const hardware = screen.getByRole("region", { name: "Rechner" });
  expect(hardware.textContent).toContain("Arbeitsspeicher: 16 GB");
  expect(hardware.textContent).toContain("alle drei Stufen werden angeboten");
  expect(within(hardware).queryAllByRole("button")).toHaveLength(0);
  expect(within(hardware).queryAllByRole("radio")).toHaveLength(0);
  const levels = screen.getByRole("region", { name: "Stufen des Antwortmodells" });
  const items = within(levels)
    .getAllByRole("listitem")
    .map((li) => li.textContent);
  expect(items[0]).toContain("Schnell");
  expect(items[0]).toContain("bereit");
  expect(items[1]).toContain("nicht geladen (5,1 GB)");
  expect(items[1]).toContain("wenn du die Stufe dort wählst");
  expect(items[2]).toContain("nicht geladen (7,6 GB)");
  expect(within(levels).queryAllByRole("button")).toHaveLength(0);
  const storage = screen.getByRole("region", { name: "Modellordner" });
  expect(storage.textContent).toMatch(/Modellordner: C:\\Users\\Beispiel/);
  expect(storage.textContent).toContain("120,0 GB");
  expect(within(storage).getByRole("button", { name: "Speicherort zeigen" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Offline-Paket wählen …" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Integrität prüfen" })).toBeTruthy();
});

test("L27 below the minimum: rating sentence, higher levels not offered", async () => {
  await fresh({ scenarios: ["weak-machine"] });
  render(Settings);
  await openAdvanced();
  expect(screen.getByRole("region", { name: "Rechner" }).textContent).toContain(
    "angeboten wird nur „Schnell“",
  );
  const items = within(screen.getByRole("region", { name: "Stufen des Antwortmodells" }))
    .getAllByRole("listitem")
    .map((li) => li.textContent);
  expect(items[1]).toContain("auf diesem Rechner nicht angeboten");
  expect(items[2]).toContain("auf diesem Rechner nicht angeboten");
});

test("L27 L23 a failed take-over shows below the package and at the level", async () => {
  const mock = await fresh();
  spied(mock);
  mock.modelFiles.failChecksumOnce("gemma-4-e4b/gemma-4-E4B-it-Q4_K_M.gguf");
  render(Settings);
  await openAdvanced();
  // The base equipment is ready: the package is taken over without a question.
  await fireEvent.click(screen.getByRole("button", { name: "Offline-Paket wählen …" }));
  await screen.findByText("„Ausgewogen“ wurde nicht übernommen.");
  const levels = screen.getByRole("region", { name: "Stufen des Antwortmodells" });
  expect(
    within(levels).getByRole("region", { name: "Übernahme unterbrochen" }).textContent,
  ).toMatch(/Eine Datei im Offline-Paket ist beschädigt/);
  const packageSection = screen.getByRole("region", { name: "Offline-Paket" });
  expect(packageSection.textContent).toMatch(/Eine Datei im Offline-Paket ist beschädigt/);
  expect(
    within(packageSection).getByRole("button", { name: "Anderen Ordner wählen …" }),
  ).toBeTruthy();
  // Thorough came after the failure and was not taken; nothing asked or downloaded it.
  expect(setup.level("thorough")?.ready).toBe(false);
});

test("L28 „Integrität prüfen“: own sync with full, progress, summary, only the changed file again", async () => {
  const mock = await fresh();
  await mock.whenIdle();
  const calls = spied(mock);
  mock.disk.modifyInPlace("C:\\Ablage\\notizen.md");
  render(Settings);
  await openAdvanced();
  expect(screen.getByText(/jede Datei über ihren Inhalt/)).toBeTruthy();
  const button = screen.getByRole("button", { name: "Integrität prüfen" });
  await fireEvent.click(button);
  await fireEvent.click(button);
  await screen.findByText(/Dateien geprüft, 1 neu eingelesen\./);
  expect(calls.sync).toHaveLength(1);
  expect(calls.sync![0]).toMatchObject({ mode: "full" });
  expect(screen.getByText("7 Dateien geprüft, 1 neu eingelesen.")).toBeTruthy();
  const integrityRegion = screen.getByRole("region", { name: "Integrität prüfen" });
  expect(within(integrityRegion).getByRole("status").textContent).toBe("Prüfung beendet");
});

test("L28 while the check runs: progress and „Abbrechen“; a cancel is no error", async () => {
  const mock = await fresh({ scenarios: ["ingesting"] });
  await mock.whenIdle();
  const calls = spied(mock);
  render(Settings);
  await openAdvanced();
  await fireEvent.click(screen.getByRole("button", { name: "Integrität prüfen" }));
  await screen.findByRole("progressbar", { name: "Fortschritt der Prüfung" });
  expect(screen.getByText(/Geprüft: \d+ von \d+ Dateien/)).toBeTruthy();
  expect(
    (screen.getByRole("button", { name: "Integrität prüfen" }) as HTMLButtonElement).disabled,
  ).toBe(true);
  await fireEvent.click(screen.getByRole("button", { name: "Abbrechen" }));
  await screen.findByText("Prüfung abgebrochen.", { selector: "p:not([role=status])" });
  // The end is announced also after a cancel (L35).
  const integrityRegion = screen.getByRole("region", { name: "Integrität prüfen" });
  expect(within(integrityRegion).getByRole("status").textContent).toBe("Prüfung abgebrochen.");
  expect(calls.cancel).toHaveLength(1);
  expect(screen.queryByText("Die Prüfung ließ sich nicht durchführen.")).toBeNull();
});

test("L28 L35 a failed check: sentence with details, and its end is announced", async () => {
  const mock = await fresh();
  await mock.whenIdle();
  spied(mock, {
    sync: async () => {
      throw { kind: "store", message: "index cannot be read" } satisfies ApiError;
    },
  });
  render(Settings);
  await openAdvanced();
  await fireEvent.click(screen.getByRole("button", { name: "Integrität prüfen" }));
  await screen.findByText("Die Prüfung ließ sich nicht durchführen.", {
    selector: "p:not([role=status])",
  });
  const integrityRegion = screen.getByRole("region", { name: "Integrität prüfen" });
  expect(within(integrityRegion).getByRole("status").textContent).toBe(
    "Die Prüfung ließ sich nicht durchführen.",
  );
  await fireEvent.click(within(integrityRegion).getByRole("button", { name: "Details" }));
  expect(within(integrityRegion).getByText("index cannot be read")).toBeTruthy();
  expect(
    (screen.getByRole("button", { name: "Integrität prüfen" }) as HTMLButtonElement).disabled,
  ).toBe(false);
});

test("L30 a double click on „Integrität prüfen“ while the first check runs starts it once", async () => {
  const mock = await fresh();
  let release = () => {};
  const gate = new Promise<void>((resolve) => (release = resolve));
  const calls = spied(mock, {
    sync: async (args) => {
      await gate;
      return mock.api.sync(args);
    },
  });
  render(Settings);
  await openAdvanced();
  const button = screen.getByRole("button", { name: "Integrität prüfen" });
  await fireEvent.click(button);
  await fireEvent.click(button);
  expect(calls.sync).toHaveLength(1);
  expect((button as HTMLButtonElement).disabled).toBe(true);
  release();
  await screen.findByText(/Dateien geprüft/);
  expect(calls.sync).toHaveLength(1);
});

test("L03 subscriptions end with the component: settings and setup mounted and removed five times", async () => {
  const mock = await fresh();
  const active = new Map<EventName, number>();
  const calls: string[] = [];
  const listen = mock.listen.bind(mock);
  spied(mock);
  const api = backend.api;
  useBackend({
    ...mock,
    api,
    listen: async (event, handler) => {
      active.set(event, (active.get(event) ?? 0) + 1);
      const stop = await listen(event, (payload) => {
        calls.push(event);
        handler(payload);
      });
      return () => {
        active.set(event, (active.get(event) ?? 1) - 1);
        stop();
      };
    },
  });
  for (let i = 0; i < 5; i++) {
    const settings = render(Settings);
    await fireEvent.click(screen.getByRole("button", { name: "Erweitert" }));
    setup.reportStep(3);
    const steps = render(Setup);
    await settle();
    settings.unmount();
    steps.unmount();
  }
  // Also a component removed before `listen` answered.
  render(Settings).unmount();
  await settle();
  expect([...active.values()].every((n) => n === 0)).toBe(true);
  calls.length = 0;
  mock.emit("settings_changed", await mock.api.get_settings());
  mock.emit("scope_changed", {
    op: null,
    event: { type: "folder_available", folder: "C:\\Ablage" },
  });
  mock.emit("ingest_progress", {
    op: null,
    event: {
      path: "C:\\Ablage\\a.md",
      status: { type: "queued" },
      completed: 0,
      total: 1,
      size_bytes: null,
    },
    waiting: null,
  });
  mock.emit("ingest_finished", { op: null });
  expect(calls).toEqual([]);
});

test("L29 every category at the download has a German and an English sentence, never the raw kind", async () => {
  const kinds: ErrorKind[] = [
    "not_found",
    "unsupported_format",
    "invalid_input",
    "parse",
    "chunk",
    "model",
    "embedding_mismatch",
    "index",
    "network",
    "storage_full",
    "checksum_mismatch",
    "model_missing",
    "generator",
    "store",
    "resource_busy",
    "config",
    "io",
  ];
  for (const language of ["de", "en"] as const) {
    for (const kind of kinds) {
      const mock = await fresh({ scenarios: ["first-run"], language });
      spied(mock, {
        provide_models: async () => {
          throw { kind, message: `technical ${kind}` } satisfies ApiError;
        },
      });
      setup.reportStep(2);
      const view = render(Setup);
      await fireEvent.click(
        screen.getByRole("button", { name: /GB herunterladen$|^Download .* GB$/ }),
      );
      const card = await screen.findByRole("region", {
        name: language === "de" ? "Download unterbrochen" : "Download interrupted",
      });
      const sentence = card.querySelector("h3 + p")!.textContent!;
      expect(sentence.length, `${language} ${kind}`).toBeGreaterThan(20);
      expect(sentence, `${language} ${kind}`).not.toMatch(new RegExp(String.raw`\b${kind}\b`));
      expect(sentence).not.toMatch(/settings\./);
      if (language === "en") expect(sentence).not.toMatch(/[äöüß]/);
      view.unmount();
    }
  }
  i18n.language = "de";
});

test("L30 a refusal stands at the place and stays repeatable; double clicks start once", async () => {
  const mock = await fresh({ scenarios: ["first-run"] });
  let failNext = true;
  const calls = spied(mock, {
    provide_models: async (args) => {
      if (failNext) {
        failNext = false;
        throw { kind: "io", message: "cannot write the model folder" } satisfies ApiError;
      }
      return mock.api.provide_models(args);
    },
    reveal_model_folder: async () => {
      throw { kind: "io", message: "explorer did not start" } satisfies ApiError;
    },
  });
  setup.reportStep(2);
  render(Setup);
  const button = screen.getByRole("button", { name: /GB herunterladen$/ });
  await fireEvent.click(button);
  await fireEvent.click(button);
  const card = await screen.findByRole("region", { name: "Download unterbrochen" });
  expect(calls.provide_models).toHaveLength(1);
  await fireEvent.click(within(card).getByRole("button", { name: "Erneut versuchen" }));
  await screen.findByText("Alle Modelle sind bereit.");
  expect(calls.provide_models).toHaveLength(2);
  render(Settings);
  await fireEvent.click(screen.getByRole("button", { name: "Erweitert" }));
  await fireEvent.click(screen.getByRole("button", { name: "Speicherort zeigen" }));
  await screen.findByText("Der Speicherort ließ sich nicht zeigen.");
});

test("L31 unexpected data: no size, no free space, 0 bytes of memory, all sizes unknown", async () => {
  const mock = await fresh({ scenarios: ["first-run"] });
  const odd = async (): Promise<SetupState> => {
    const state = await mock.api.setup_state();
    return {
      ...state,
      hardware: { total_ram_bytes: 0, logical_cpus: 0 },
      download_bytes: 0,
      unknown_sizes: 3,
      storage: { dir: "", free_bytes: 0 },
      levels: state.levels.map((l) => ({ ...l, download_bytes: 0, unknown_sizes: 3 })),
    };
  };
  spied(mock, { setup_state: odd });
  await setup.refresh();
  render(Setup);
  expect(screen.getByText("Arbeitsspeicher: 0 GB")).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: "Weiter" }));
  expect(screen.getByText("Größe des Downloads: noch nicht bekannt")).toBeTruthy();
  expect(screen.getByText("Frei auf diesem Laufwerk: 0,0 GB")).toBeTruthy();
  expect(screen.getByRole("button", { name: "0,0 GB herunterladen" })).toBeTruthy();
  render(Settings);
  await fireEvent.click(screen.getByRole("button", { name: "Erweitert" }));
  expect(screen.getAllByText(/nicht geladen \(noch nicht bekannt\)/).length).toBeGreaterThan(0);
});

test("L32 text from the backend is never inserted as HTML", async () => {
  const mock = await fresh({ scenarios: ["first-run"] });
  const evil = "<img src=x onerror=alert(1)><script>alert(2)</script>";
  spied(mock, {
    setup_state: async () => {
      const state = await mock.api.setup_state();
      return { ...state, storage: { ...state.storage, dir: `C:\\${evil}` } };
    },
    provide_models: async () => {
      throw { kind: "network", message: evil } satisfies ApiError;
    },
  });
  await setup.refresh();
  setup.reportStep(2);
  render(Setup);
  expect(screen.getByText(`Modellordner: C:\\${evil}`)).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: /GB herunterladen$/ }));
  await screen.findByRole("region", { name: "Download unterbrochen" });
  expect(screen.getByText(evil)).toBeTruthy();
  expect(document.querySelector("img, script")).toBeNull();
});

test("L39 with English the settings and the setup are English throughout", async () => {
  await fresh({ scenarios: ["first-run"], language: "en" });
  render(Settings);
  await screen.findByRole("group", { name: "Language" });
  await fireEvent.click(screen.getByRole("button", { name: "Advanced" }));
  render(Setup);
  await fireEvent.click(screen.getByRole("button", { name: "Next" }));
  const text = document.body.textContent ?? "";
  // Only the own names of the languages and the paths of the mock are not English.
  const withoutNames = text.replace("Deutsch", "").replace(/C:\\Users\\Beispiel\S*/g, "");
  // German letters and the German opening quote (English quotes are “…”).
  expect(withoutNames.match(/.{0,40}[äöüÄÖÜß„].{0,40}/)?.[0] ?? "").toBe("");
  expect(text).toContain("Download 4.5 GB");
  const names = { fast: "Fast", balanced: "Balanced", thorough: "Thorough" };
  for (const level of ANSWER_LEVELS) expect(text).toContain(names[level]);
  i18n.language = "de";
});
