// The first-run setup (L17 to L25, L04, L35) against the mock backend.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ApiError, ProvideModelsArgs, SetupState } from "$api";
import { navigation, navigate, setup } from "$shell";
import Settings from "./Settings.svelte";
import Setup from "./Setup.svelte";
import { fresh, settle, spied } from "./testkit";

const FIRST_RUN = { scenarios: ["first-run" as const] };
const BALANCED_MODEL = "gemma-4-e4b/gemma-4-E4B-it-Q4_K_M.gguf";
const FAST_MODEL = "gemma-4-e2b/gemma-4-E2B-it-Q4_K_M.gguf";

beforeEach(() => navigate("setup"));
afterEach(() => vi.restoreAllMocks());

const downloadButton = () => screen.getByRole("button", { name: /GB herunterladen$/ });
const tiles = () => within(screen.getByRole("list", { name: "Schritte der Einrichtung" }));

async function toModels() {
  render(Setup);
  await fireEvent.click(await screen.findByRole("button", { name: "Weiter" }));
  return downloadButton();
}

/** Holds the model fetches once the base equipment stands above 0 %. */
async function holdAbove0(mock: Awaited<ReturnType<typeof fresh>>) {
  let held = false;
  await mock.listen("model_progress", () => {
    if (!held && (setup.level("fast")?.progress?.fraction ?? 0) > 0) {
      held = true;
      mock.modelFiles.hold();
    }
  });
  return () => held;
}

test("L17 three tiles with their state; the step on display is reported to the shell", async () => {
  await fresh(FIRST_RUN);
  render(Setup);
  const list = tiles();
  const buttons = list.getAllByRole("button");
  expect(buttons.map((b) => b.querySelector(".name")?.textContent)).toEqual([
    "Rechner",
    "Modelle",
    "Erster Ordner",
  ]);
  expect(buttons[0].getAttribute("aria-current")).toBe("step");
  expect(buttons.map((b) => b.querySelector(".state")?.textContent?.trim())).toEqual([
    "aktuell",
    "offen",
    "offen",
  ]);
  expect(setup.step).toBe(1);
  // A tile that cannot be reached yet does nothing.
  await fireEvent.click(buttons[2]);
  expect(setup.step).toBe(1);
  await fireEvent.click(screen.getByRole("button", { name: "Weiter" }));
  expect(setup.step).toBe(2);
  expect(buttons[1].getAttribute("aria-current")).toBe("step");
  expect(buttons[0].querySelector(".state")?.textContent?.trim()).toBe("erledigt");
  await fireEvent.click(downloadButton());
  await waitFor(() => expect(setup.step).toBe(3));
  expect(buttons[2].getAttribute("aria-current")).toBe("step");
  // Back to step 1 and on again with the tiles.
  await fireEvent.click(buttons[0]);
  expect(setup.step).toBe(1);
  await fireEvent.click(buttons[2]);
  expect(setup.step).toBe(3);
  expect(list.getAllByRole("listitem")).toHaveLength(3);
});

test("L18 step 1 names memory and rating; from the minimum on it has Weiter", async () => {
  await fresh(FIRST_RUN);
  render(Setup);
  expect(screen.getByText("Arbeitsspeicher: 16 GB")).toBeTruthy();
  expect(screen.getByText("Einstufung: erfüllt die Mindestanforderung")).toBeTruthy();
  expect(screen.getByText(/erfüllt die Mindestanforderung von 16 GB/)).toBeTruthy();
  expect(screen.getByRole("button", { name: "Weiter" })).toBeTruthy();
  expect(screen.queryByRole("region", { name: "Unter der Mindestanforderung" })).toBeNull();
});

test("L18 below the minimum: a warning card, no switch, „Trotzdem mit „Schnell“ einrichten“", async () => {
  await fresh({ scenarios: ["weak-machine"] });
  render(Setup);
  expect(screen.getByText("Arbeitsspeicher: 4 GB")).toBeTruthy();
  const card = screen.getByRole("region", { name: "Unter der Mindestanforderung" });
  const heading = within(card).getByRole("heading", { name: "Unter der Mindestanforderung" });
  expect(["H2", "H3"]).toContain(heading.tagName);
  expect(card.getAttribute("aria-labelledby")).toBe(heading.id);
  expect(card.getAttribute("role")).not.toBe("alert");
  expect(document.querySelector('[role="alert"]')).toBeNull();
  expect(heading.querySelector("svg")).not.toBeNull();
  expect(card.textContent).toMatch(/weniger als 16 GB Arbeitsspeicher/);
  expect(card.textContent).toMatch(/nur mit der Stufe „Schnell“/);
  expect(card.textContent).toMatch(/ohne Sortiermodell/);
  expect(card.textContent).toMatch(/dauern dann länger/);
  expect(card.textContent).toMatch(/keine zugesagten Zeiten/);
  expect(card.textContent).toMatch(/eine Einstellung, die sie hochsetzt, gibt es nicht/);
  // No switch for the rating anywhere in the step.
  expect(document.querySelectorAll("input, select")).toHaveLength(0);
  expect(screen.queryByRole("button", { name: "Weiter" })).toBeNull();
  await fireEvent.click(screen.getByRole("button", { name: "Trotzdem mit „Schnell“ einrichten" }));
  expect(setup.step).toBe(2);
});

test("L19 step 2 lists the base equipment in order with role and size; nothing loads before the click", async () => {
  const mock = await fresh(FIRST_RUN);
  const calls = spied(mock);
  const button = await toModels();
  const list = screen.getByRole("list", { name: "Modelle der Grundausstattung" });
  const roles = within(list)
    .getAllByRole("listitem")
    .map((li) => li.querySelector(".role")?.textContent);
  expect(roles).toEqual([
    "Dokumentaufbau",
    "Tabellen",
    "Texterkennung (Zeilen finden)",
    "Texterkennung (Zeichen lesen)",
    "Suchmodell",
    "Sortiermodell",
    "Antwortmodell „Schnell“",
  ]);
  expect(setup.state?.models.map((m) => m.role)).toEqual([
    "layout",
    "table_structure",
    "ocr_detection",
    "ocr_recognition",
    "embedding",
    "reranker",
    "generator",
  ]);
  // Sizes per model; a model with a file of unknown size says "mindestens".
  expect(within(list).getAllByRole("listitem")[6].textContent).toContain("3,2 GB");
  expect(within(list).getAllByRole("listitem")[4].textContent).toContain("mindestens 0,3 GB");
  expect(screen.getByText("Größe des Downloads: mindestens 4,5 GB")).toBeTruthy();
  expect(
    screen.getByText(/Modellordner: C:\\Users\\Beispiel\\AppData\\Local\\RagOxide\\models/),
  ).toBeTruthy();
  expect(screen.getByText("Frei auf diesem Laufwerk: 120,0 GB")).toBeTruthy();
  expect(button.textContent).toBe("4,5 GB herunterladen");
  expect(screen.getByRole("button", { name: "Offline-Paket wählen …" })).toBeTruthy();
  await settle();
  expect(calls.provide_models).toBeUndefined();
  expect(setup.downloading).toBe(false);
  await fireEvent.click(button);
  await waitFor(() => expect(calls.provide_models).toHaveLength(1));
  expect(calls.provide_models![0]).toMatchObject({ level: "fast", source: null });
});

test("L19 below the minimum the ranking model is not in the list", async () => {
  await fresh({ scenarios: ["weak-machine"] });
  render(Setup);
  await fireEvent.click(screen.getByRole("button", { name: "Trotzdem mit „Schnell“ einrichten" }));
  const list = screen.getByRole("list", { name: "Modelle der Grundausstattung" });
  expect(list.textContent).not.toContain("Sortiermodell");
  expect(list.textContent).toContain("Suchmodell");
});

test("L20 with an unknown size and too little space it warns and the download stays possible", async () => {
  const mock = await fresh({ scenarios: ["download-disk-full"] });
  const calls = spied(mock);
  const button = await toModels();
  const warning = screen.getByRole("region", { name: "Zu wenig Platz" });
  expect(warning.textContent).toContain("Es fehlen mindestens 1,5 GB");
  expect((button as HTMLButtonElement).disabled).toBe(false);
  await fireEvent.click(within(warning).getByRole("button", { name: "Speicherort zeigen" }));
  await waitFor(() => expect(calls.reveal_model_folder).toHaveLength(1));
  expect(mock.opened.at(-1)).toMatchObject({ action: "reveal", id: null });
  expect(screen.getByRole("button", { name: "Offline-Paket wählen …" })).toBeTruthy();
});

test("L20 with all sizes known and too little space the download is locked and names what is missing", async () => {
  const mock = await fresh(FIRST_RUN);
  const known = async (): Promise<SetupState> => {
    const state = await mock.api.setup_state();
    const levels = state.levels.map((l) =>
      l.level === "fast" ? { ...l, download_bytes: 4_000_000_000, unknown_sizes: 0 } : l,
    );
    return {
      ...state,
      download_bytes: 4_000_000_000,
      unknown_sizes: 0,
      levels,
      storage: { ...state.storage, free_bytes: 1_900_000_000 },
    };
  };
  const calls = spied(mock, { setup_state: known });
  await setup.refresh();
  const button = await toModels();
  const warning = screen.getByRole("region", { name: "Zu wenig Platz" });
  expect(warning.textContent).toContain("Es fehlen 2,1 GB");
  expect(warning.textContent).not.toContain("mindestens");
  expect((button as HTMLButtonElement).disabled).toBe(true);
  await fireEvent.click(button);
  await settle();
  expect(calls.provide_models).toBeUndefined();
  expect(within(warning).getByRole("button", { name: "Speicherort zeigen" })).toBeTruthy();
  expect(warning.textContent).toContain("Offline-Paket");
  expect(screen.getByRole("button", { name: "Offline-Paket wählen …" })).toBeTruthy();
});

test("L21 the bar follows setup.level(fast).progress, each model has its state, pause and resume", async () => {
  const mock = await fresh(FIRST_RUN);
  const calls = spied(mock);
  const held = await holdAbove0(mock);
  await fireEvent.click(await toModels());
  await waitFor(() => expect(held()).toBe(true));
  await settle();
  const bar = screen.getByRole("progressbar", { name: "Download der Grundausstattung" });
  const expected = Math.floor(setup.level("fast")!.progress!.fraction * 100);
  expect(Number(bar.getAttribute("aria-valuenow"))).toBe(expected);
  expect(screen.getByText(`Wird geladen: ${expected} %`)).toBeTruthy();
  const states = [
    ...screen
      .getByRole("list", { name: "Modelle der Grundausstattung" })
      .querySelectorAll(".state"),
  ].map((s) => s.textContent?.trim());
  expect(states).toContain("lädt");
  expect(states).toContain("wartet");
  // Step 3 is usable meanwhile.
  expect(screen.getByRole("button", { name: "Ordner anmelden" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Fertig, zur Bibliothek" })).toBeTruthy();
  // Pause: "Angehalten bei n %" from setup.level("fast").paused.
  await fireEvent.click(screen.getByRole("button", { name: "Anhalten" }));
  await waitFor(() => expect(setup.level("fast")?.paused).not.toBeNull());
  const paused = setup.level("fast")!.paused!;
  expect(screen.getByText(`Angehalten bei ${Math.floor(paused.fraction * 100)} %`)).toBeTruthy();
  // Resume continues at the part that is there, not at 0.
  await fireEvent.click(screen.getByRole("button", { name: "Fortsetzen" }));
  await waitFor(() => expect(calls.provide_models).toHaveLength(2));
  expect(calls.provide_models![1]).toMatchObject({ level: "fast", source: null });
  await waitFor(() => expect(setup.level("fast")?.progress).not.toBeNull());
  expect(setup.level("fast")!.progress!.doneBytes).toBeGreaterThanOrEqual(paused.doneBytes);
  expect(setup.level("fast")!.progress!.doneBytes).toBeGreaterThan(0);
  mock.modelFiles.release();
  await waitFor(() => expect(screen.getByText("Alle Modelle sind bereit.")).toBeTruthy());
  await waitFor(() =>
    expect(
      [
        ...screen
          .getByRole("list", { name: "Modelle der Grundausstattung" })
          .querySelectorAll(".state"),
      ].every((s) => s.textContent?.trim() === "bereit"),
    ).toBe(true),
  );
});

test("L22 network: what stays, resume, offline package, firewall or proxy with both services", async () => {
  const mock = await fresh({ scenarios: ["download-network-error"] });
  const calls = spied(mock);
  await fireEvent.click(await toModels());
  const card = await screen.findByRole("region", { name: "Download unterbrochen" });
  expect(card.textContent).toMatch(/Was schon geladen ist, bleibt erhalten/);
  expect(card.textContent).toMatch(/Firewall oder einem Proxy/);
  expect(card.textContent).toMatch(/Hugging Face und GitHub/);
  expect(within(card).getByRole("button", { name: "Offline-Paket wählen …" })).toBeTruthy();
  const details = within(card).getByRole("button", { name: "Details" });
  expect(details.getAttribute("aria-expanded")).toBe("false");
  await fireEvent.click(details);
  expect(details.getAttribute("aria-expanded")).toBe("true");
  expect(within(card).getByText(/connection reset while downloading/)).toBeTruthy();
  await fireEvent.click(within(card).getByRole("button", { name: "Fortsetzen" }));
  await waitFor(() => expect(calls.provide_models).toHaveLength(2));
  expect(calls.provide_models![1]).toMatchObject({ source: null });
  await screen.findByText("Alle Modelle sind bereit.");
});

test("L22 a damaged download: deleted, „Neu laden“ downloads again", async () => {
  const mock = await fresh({ scenarios: ["download-checksum-error"] });
  const calls = spied(mock);
  await fireEvent.click(await toModels());
  const card = await screen.findByRole("region", { name: "Download unterbrochen" });
  expect(card.textContent).toMatch(/beschädigt und wurde gelöscht/);
  expect(card.textContent).not.toMatch(/Offline-Paket/);
  await fireEvent.click(within(card).getByRole("button", { name: "Neu laden" }));
  await waitFor(() => expect(calls.provide_models).toHaveLength(2));
  expect(calls.provide_models![1]).toMatchObject({ source: null });
});

test("L22 storage full: what is missing for the rest, show storage location, resume", async () => {
  const mock = await fresh({ scenarios: ["download-disk-full"] });
  const calls = spied(mock);
  await fireEvent.click(await toModels());
  const card = await screen.findByRole("region", { name: "Download unterbrochen" });
  expect(card.textContent).toMatch(/nicht genug Platz/);
  expect(card.textContent).toMatch(/Für den Rest fehlen (mindestens )?\d+,\d GB/);
  await fireEvent.click(within(card).getByRole("button", { name: "Speicherort zeigen" }));
  await waitFor(() => expect(calls.reveal_model_folder).toHaveLength(1));
  expect(within(card).getByRole("button", { name: "Fortsetzen" })).toBeTruthy();
});

test("L22 models without a source: not ready for download, the way is the offline package, nothing about the network", async () => {
  const mock = await fresh({ scenarios: ["models-without-source"] });
  spied(mock);
  await fireEvent.click(await toModels());
  const card = await screen.findByRole("region", { name: "Download unterbrochen" });
  expect(card.textContent).toMatch(/noch nicht zum Download bereit/);
  expect(card.textContent).toMatch(/nur mit einem Offline-Paket/);
  expect(card.textContent).not.toMatch(/Verbindung|Netz|Störung|Firewall/);
  expect(within(card).getByRole("button", { name: "Offline-Paket wählen …" })).toBeTruthy();
  expect(within(card).queryByRole("button", { name: /Fortsetzen|Erneut versuchen/ })).toBeNull();
});

test("L22 any other category: a general sentence and the technical text", async () => {
  const mock = await fresh(FIRST_RUN);
  spied(mock, {
    provide_models: async () => {
      throw { kind: "store", message: "store error: database is locked" } satisfies ApiError;
    },
  });
  await fireEvent.click(await toModels());
  const card = await screen.findByRole("region", { name: "Download unterbrochen" });
  const sentence = within(card).getByText(/ließen sich nicht bereitstellen/);
  expect(sentence.textContent).not.toContain("store");
  expect(within(card).getByText("store error: database is locked")).toBeTruthy();
  expect(within(card).getByRole("button", { name: "Erneut versuchen" })).toBeTruthy();
});

test("L22 L23 a damaged file in the offline package: its own text, other folder or the network, never the same package again", async () => {
  const mock = await fresh(FIRST_RUN);
  const calls = spied(mock);
  mock.modelFiles.failChecksumOnce(FAST_MODEL);
  const first = render(Setup);
  await fireEvent.click(screen.getByRole("button", { name: "Weiter" }));
  await fireEvent.click(screen.getByRole("button", { name: "Offline-Paket wählen …" }));
  const text = /Eine Datei im Offline-Paket ist beschädigt und wurde nicht übernommen/;
  await screen.findAllByText(text);
  expect(setup.level("fast")?.error?.kind).toBe("checksum_mismatch");
  const fromPackage = (calls.provide_models as ProvideModelsArgs[]).filter(
    (c) => c.source === "E:\\RagOxide-Offline",
  );
  expect(fromPackage).toHaveLength(1);
  // To the library and back: the text about the package stays (state on module level).
  first.unmount();
  navigate("library");
  render(Setup);
  navigate("setup");
  expect((await screen.findAllByText(text)).length).toBeGreaterThan(0);
  expect(screen.queryByText(/beschädigt und wurde gelöscht/)).toBeNull();
  expect(screen.getAllByRole("button", { name: "Anderen Ordner wählen …" }).length).toBeGreaterThan(
    0,
  );
  await settle();
  // Nothing takes over the same package again by itself.
  expect(
    (calls.provide_models as ProvideModelsArgs[]).filter(
      (c) => c.source === "E:\\RagOxide-Offline",
    ),
  ).toHaveLength(1);
  expect(calls.offline_package_levels).toHaveLength(2);
  await fireEvent.click(screen.getAllByRole("button", { name: "Aus dem Netz laden" })[0]);
  await waitFor(() => expect(calls.provide_models).toHaveLength(2));
  expect((calls.provide_models as ProvideModelsArgs[])[1]).toMatchObject({ source: null });
  await screen.findByText("Alle Modelle sind bereit.");
});

test("L22 the way is kept on module level: a damaged package chosen under „Erweitert“ shows the package text in the setup", async () => {
  const mock = await fresh(FIRST_RUN);
  spied(mock);
  mock.modelFiles.failChecksumOnce(FAST_MODEL);
  const settings = render(Settings);
  await fireEvent.click(screen.getByRole("button", { name: "Erweitert" }));
  await fireEvent.click(screen.getByRole("button", { name: "Offline-Paket wählen …" }));
  await waitFor(() => expect(setup.level("fast")?.error?.kind).toBe("checksum_mismatch"));
  settings.unmount();
  // The setup has no run of its own; only the way remembered for the level tells it.
  setup.reportStep(2);
  render(Setup);
  const card = await screen.findByRole("region", { name: "Übernahme unterbrochen" });
  expect(card.textContent).toMatch(/Eine Datei im Offline-Paket ist beschädigt/);
  expect(within(card).getByRole("button", { name: "Aus dem Netz laden" })).toBeTruthy();
  expect(within(card).getByRole("button", { name: "Anderen Ordner wählen …" })).toBeTruthy();
  expect(within(card).queryByRole("button", { name: "Neu laden" })).toBeNull();
});

test("L23 the package with every level: copy progress, then the levels taken over", async () => {
  const mock = await fresh({ scenarios: ["first-run", "package-without-thorough"] });
  const calls = spied(mock);
  mock.modelFiles.hold();
  await toModels();
  await fireEvent.click(screen.getByRole("button", { name: "Offline-Paket wählen …" }));
  const bar = await screen.findByRole("progressbar", { name: "Übernehmen des Offline-Pakets" });
  expect(bar.getAttribute("aria-valuenow")).not.toBeNull();
  expect(screen.getByText(/Offline-Paket wird übernommen: \d+ %/)).toBeTruthy();
  mock.modelFiles.release();
  await screen.findByText("Übernommen: Schnell, Ausgewogen");
  // The end of the take-over is announced politely (L35).
  expect(screen.getAllByRole("status").map((s) => s.textContent)).toContain(
    "Offline-Paket übernommen",
  );
  expect(screen.queryByRole("region", { name: /unterbrochen$/ })).toBeNull();
  expect(calls.offline_package_levels).toHaveLength(2);
  expect((calls.provide_models as ProvideModelsArgs[]).map((c) => [c.level, c.source])).toEqual([
    ["fast", "E:\\RagOxide-Offline"],
    ["balanced", "E:\\RagOxide-Offline"],
  ]);
});

test("L23 below the minimum only „Schnell“ is taken over", async () => {
  const mock = await fresh({ scenarios: ["weak-machine"] });
  spied(mock);
  render(Setup);
  await fireEvent.click(screen.getByRole("button", { name: "Trotzdem mit „Schnell“ einrichten" }));
  await fireEvent.click(screen.getByRole("button", { name: "Offline-Paket wählen …" }));
  await screen.findByText("Übernommen: Schnell");
});

test("L23 without the base equipment in the folder it asks before anything loads", async () => {
  const mock = await fresh(FIRST_RUN);
  const fromPackage = vi.spyOn(setup, "provideFromPackage");
  const calls = spied(mock, {
    // The dialog returns a folder without the base equipment (C:\Ablage).
    pick_folder: (args) => mock.api.pick_folder({ ...args, start: "C:\\Ablage" }),
  });
  await toModels();
  await fireEvent.click(screen.getByRole("button", { name: "Offline-Paket wählen …" }));
  const question = await screen.findByText(
    "Im Ordner fehlen Teile der Grundausstattung. Fehlendes herunterladen (bis zu mindestens 4,5 GB)?",
  );
  expect(question).toBeTruthy();
  await waitFor(() => expect(document.activeElement?.textContent).toBe("Anderen Ordner wählen"));
  await settle();
  expect(calls.provide_models).toBeUndefined();
  expect(fromPackage).not.toHaveBeenCalled();
  await fireEvent.click(screen.getByRole("button", { name: "Herunterladen" }));
  await waitFor(() => expect(fromPackage).toHaveBeenCalledTimes(1));
  expect(fromPackage.mock.calls[0]).toEqual(["C:\\Ablage", { downloadMissing: true }]);
  await screen.findByText("Übernommen: Schnell");
});

test("L23 L57 (e) a running download of the base equipment is ended before the package, which then copies", async () => {
  const mock = await fresh(FIRST_RUN);
  const cancel = vi.spyOn(setup, "cancelProvide");
  const fromPackage = vi.spyOn(setup, "provideFromPackage");
  const statuses: string[] = [];
  await mock.listen("model_progress", ({ event }) => statuses.push(event.status.type));
  mock.modelFiles.hold();
  await fireEvent.click(await toModels());
  await waitFor(() => expect(setup.level("fast")?.progress).not.toBeNull());
  statuses.length = 0;
  await fireEvent.click(screen.getByRole("button", { name: "Offline-Paket wählen …" }));
  await waitFor(() => expect(fromPackage).toHaveBeenCalled());
  mock.modelFiles.release();
  await screen.findByText(/Übernommen: Schnell/);
  expect(cancel).toHaveBeenCalledWith("fast");
  expect(cancel.mock.invocationCallOrder[0]).toBeLessThan(fromPackage.mock.invocationCallOrder[0]);
  expect(fromPackage.mock.calls[0]).toEqual(["E:\\RagOxide-Offline"]);
  expect(statuses).toContain("copying");
  expect(statuses).not.toContain("downloading");
  expect(setup.level("fast")?.ready).toBe(true);
});

test("L23 a higher level fails with a damaged file: taken levels, the failed one with the package text", async () => {
  const mock = await fresh(FIRST_RUN);
  spied(mock);
  mock.modelFiles.failChecksumOnce(BALANCED_MODEL);
  await toModels();
  await fireEvent.click(screen.getByRole("button", { name: "Offline-Paket wählen …" }));
  await screen.findByText("„Ausgewogen“ wurde nicht übernommen.");
  expect(screen.getAllByRole("status").map((s) => s.textContent)).toContain(
    "Offline-Paket nicht vollständig übernommen",
  );
  expect(screen.getByText("Übernommen: Schnell")).toBeTruthy();
  const card = screen.getByRole("region", { name: "Übernahme unterbrochen" });
  expect(card.textContent).toMatch(/Eine Datei im Offline-Paket ist beschädigt/);
  expect(within(card).getByRole("button", { name: "Anderen Ordner wählen …" })).toBeTruthy();
  expect(setup.level("balanced")?.error?.kind).toBe("checksum_mismatch");
});

test("L24 L04 step 3 registers a folder through the dialog, also while the models download", async () => {
  const mock = await fresh(FIRST_RUN);
  const calls = spied(mock);
  mock.modelFiles.hold();
  await fireEvent.click(await toModels());
  await waitFor(() => expect(setup.step).toBe(3));
  await fireEvent.click(screen.getByRole("button", { name: "Ordner anmelden" }));
  const list = await screen.findByRole("list", { name: "Angemeldete Ordner" });
  await waitFor(() =>
    expect(list.textContent).toContain("C:\\Users\\Beispiel\\Dokumente\\Projekte"),
  );
  expect(calls.pick_folder).toEqual([{ purpose: "watch", start: null }]);
  expect(calls.add_folder).toEqual([{ path: "C:\\Users\\Beispiel\\Dokumente\\Projekte" }]);
  await waitFor(() => expect(list.textContent).toContain("Aktuell"));
  expect(setup.downloading).toBe(true);
  mock.modelFiles.release();
});

test("L04 a closed dialog changes nothing; a refusal stands as a sentence at the place", async () => {
  const mock = await fresh();
  let refuse = false;
  const calls = spied(mock, {
    pick_folder: async (args) => (refuse ? mock.api.pick_folder(args) : null),
    add_folder: async () => {
      throw {
        kind: "invalid_input",
        message: "C:\\x lies in an excluded folder",
      } satisfies ApiError;
    },
  });
  setup.reportStep(3);
  render(Setup);
  await fireEvent.click(screen.getByRole("button", { name: "Ordner anmelden" }));
  await settle();
  expect(calls.add_folder).toBeUndefined();
  expect(screen.queryByText("Der Ordner ließ sich nicht anmelden.")).toBeNull();
  refuse = true;
  await fireEvent.click(screen.getByRole("button", { name: "Ordner anmelden" }));
  await screen.findByText("Der Ordner ließ sich nicht anmelden.");
  // The action can be repeated.
  expect(
    (screen.getByRole("button", { name: "Ordner anmelden" }) as HTMLButtonElement).disabled,
  ).toBe(false);
});

test("L24 models there but the setup unfinished: steps 1 and 2 done, „Alle Modelle sind bereit.“, step 3 open", async () => {
  await fresh({ scenarios: ["offline-installed"] });
  render(Setup);
  await waitFor(() => expect(setup.step).toBe(3));
  expect(screen.getByText("Alle Modelle sind bereit.")).toBeTruthy();
  const states = tiles()
    .getAllByRole("button")
    .map((b) => b.querySelector(".state")?.textContent?.trim());
  expect(states.slice(0, 2)).toEqual(["erledigt", "erledigt"]);
  expect(screen.getByRole("heading", { name: "Erster Ordner" })).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: "Fertig, zur Bibliothek" }));
  expect(setup.completed).toBe(true);
  expect(navigation.route).toBe("library");
});

test("L24 „Fertig“ stands ready after the consent, while the download runs and without a folder", async () => {
  const mock = await fresh({ scenarios: ["first-run"] });
  await mock.api.remove_folder({ path: "C:\\Ablage" });
  mock.modelFiles.hold();
  await toModels();
  expect(screen.queryByRole("button", { name: "Fertig, zur Bibliothek" })).toBeNull();
  await fireEvent.click(downloadButton());
  await fireEvent.click(await screen.findByRole("button", { name: "Fertig, zur Bibliothek" }));
  expect(setup.completed).toBe(true);
  expect(setup.downloading).toBe(true);
  mock.modelFiles.release();
});

test("L25 leaving and coming back: the download goes on, step and state are the same (download, paused, error)", async () => {
  const mock = await fresh({ scenarios: ["first-run", "download-network-error"] });
  mock.modelFiles.hold();
  const first = render(Setup);
  await fireEvent.click(screen.getByRole("button", { name: "Weiter" }));
  await fireEvent.click(downloadButton());
  await waitFor(() => expect(setup.level("fast")?.progress).not.toBeNull());
  first.unmount();
  navigate("library");
  expect(setup.downloading).toBe(true);
  navigate("setup");
  const second = render(Setup);
  expect(setup.step).toBe(3);
  expect(screen.getByRole("progressbar", { name: "Download der Grundausstattung" })).toBeTruthy();
  // Paused.
  await fireEvent.click(screen.getByRole("button", { name: "Anhalten" }));
  await screen.findByText(/Angehalten bei \d+ %/);
  second.unmount();
  const third = render(Setup);
  expect(screen.getByText(/Angehalten bei \d+ %/)).toBeTruthy();
  // An error.
  mock.modelFiles.release();
  await fireEvent.click(screen.getByRole("button", { name: "Fortsetzen" }));
  await screen.findByRole("region", { name: "Download unterbrochen" });
  third.unmount();
  render(Setup);
  expect(screen.getByRole("region", { name: "Download unterbrochen" })).toBeTruthy();
  expect(setup.step).toBe(3);
  // A step the user chose stays after coming back.
  await fireEvent.click(tiles().getAllByRole("button")[1]);
  expect(setup.step).toBe(2);
});

test("L35 state changes of the download are announced politely, not every step", async () => {
  const mock = await fresh(FIRST_RUN);
  const held = await holdAbove0(mock);
  await fireEvent.click(await toModels());
  const status = document.querySelector('[role="status"]')!;
  await waitFor(() => expect(status.textContent).toBe("Download der Modelle gestartet"));
  await waitFor(() => expect(held()).toBe(true));
  await fireEvent.click(screen.getByRole("button", { name: "Anhalten" }));
  await waitFor(() => expect(status.textContent).toBe("Download der Modelle angehalten"));
  mock.modelFiles.release();
  await fireEvent.click(screen.getByRole("button", { name: "Fortsetzen" }));
  await waitFor(() => expect(status.textContent).toBe("Alle Modelle sind bereit"));
});
