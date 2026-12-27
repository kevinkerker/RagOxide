// The library (L03 to L16, L29 to L32, L34, L35, L39) against the mock backend or stubs.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { expect, test, vi } from "vitest";
import {
  backend,
  useBackend,
  type ApiError,
  type DocumentRecord,
  type ErrorKind,
  type EventName,
  type LibraryScope,
} from "$api";
import {
  evidence,
  i18n,
  navigate,
  navigation,
  removedExclusions,
  resetShell,
  startStatus,
  type OverallProgress,
} from "$shell";
import Library from "./Library.svelte";
import Overall from "./Overall.svelte";
import { ERROR_KINDS } from "./model";
import { fresh, settle, spied } from "./testkit";

const PROJECTS = "C:\\Users\\Beispiel\\Dokumente\\Projekte";
const NAS = "\\\\nas\\Archiv";

/** A record for stubs of `list_documents`. */
function record(
  path: string,
  status: DocumentRecord["status"],
  extra: Partial<DocumentRecord> = {},
) {
  return {
    id: `id-${path}`,
    path,
    format: "pdf",
    title: null,
    content_hash: status.type === "indexed" ? "hash" : null,
    size_bytes: 1000,
    modified_at: 1,
    status,
    ...extra,
  } as DocumentRecord;
}

const card = (path: string) => screen.getByRole("article", { name: path });
const section = (name: RegExp | string) => screen.getByRole("region", { name }) as HTMLElement;

async function ready() {
  render(Library);
  await screen.findByRole("heading", { level: 2, name: "Dokumente" });
}

async function addProjects(mock: Awaited<ReturnType<typeof fresh>>) {
  await fireEvent.click(screen.getByRole("button", { name: "Ordner anmelden" }));
  await screen.findByRole("article", { name: PROJECTS });
  await mock.whenIdle();
  // Its documents arrive with the run of the folder watcher, without reloading.
  await waitFor(() => expect(card(PROJECTS).textContent).toContain("5 Dokumente"));
}

async function openMenu(name: string) {
  const button = await screen.findByRole("button", { name: `Aktionen für ${name}` });
  await fireEvent.click(button);
  return screen.getByRole("menu");
}

async function openGroups() {
  for (const toggle of document.querySelectorAll<HTMLButtonElement>(
    ".group .toggle[aria-expanded='false']",
  )) {
    await fireEvent.click(toggle);
  }
}

test("L01 the entry has no props, the heading stays „Bibliothek“ also while loading", async () => {
  const mock = await fresh();
  let release = () => {};
  const gate = new Promise<void>((resolve) => (release = resolve));
  spied(mock, { list_documents: async () => gate.then(() => mock.api.list_documents()) });
  render(Library);
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Bibliothek");
  // L10: loading, never "no documents".
  expect(screen.getByText("Bibliothek wird geladen …")).toBeTruthy();
  expect(screen.queryByText(/Noch keine Dokumente/)).toBeNull();
  release();
  await screen.findByRole("heading", { level: 2, name: "Dokumente" });
});

test("L05 a card per folder: full path, its documents, its state with word and sign", async () => {
  await fresh();
  await ready();
  const ablage = card("C:\\Ablage");
  expect(ablage.textContent).toContain("7 Dokumente");
  expect(within(ablage).getByText("Aktuell")).toBeTruthy();
  expect(ablage.querySelector(".state svg")).not.toBeNull();
});

test("L05 L04 reading a new folder: „Liest ein: x von y Dateien“ with a bar, until the run ends", async () => {
  const mock = await fresh({ scenarios: ["ingesting"] });
  await ready();
  const projects = await screen.findByRole("article", { name: PROJECTS });
  await within(projects).findByText(/Liest ein: \d+ von 5 Dateien/);
  const bar = within(projects).getByRole("progressbar");
  expect(Number(bar.getAttribute("aria-valuemax"))).toBe(5);
  await mock.whenIdle();
  await within(projects).findByText("Aktuell");
  expect(within(projects).queryByRole("progressbar")).toBeNull();
  // All five, the failed defekt.pdf too: a file in progress joins the list at once.
  await waitFor(() => expect(projects.textContent).toContain("5 Dokumente"));
});

test("L04 L05 „Ordner anmelden“ through the dialog for watch; a closed dialog changes nothing", async () => {
  const mock = await fresh();
  let closed = true;
  const calls = spied(mock, {
    pick_folder: async (args) => (closed ? null : mock.api.pick_folder(args)),
  });
  await ready();
  await fireEvent.click(screen.getByRole("button", { name: "Ordner anmelden" }));
  await settle();
  expect(calls.pick_folder).toEqual([{ purpose: "watch", start: null }]);
  expect(calls.add_folder).toBeUndefined();
  expect(screen.queryByText("Der Ordner ließ sich nicht anmelden.")).toBeNull();
  closed = false;
  await addProjects(mock);
  expect(calls.add_folder).toEqual([{ path: PROJECTS }]);
  await within(card(PROJECTS)).findByText("Aktuell");
  // The failed file of the new folder is in the list without reloading.
  await waitFor(() =>
    expect(within(section(/Fehlgeschlagen/)).getByText("defekt.pdf")).toBeTruthy(),
  );
});

test("L04 a refusal of add_folder stands as a sentence at the place and can be repeated", async () => {
  const mock = await fresh();
  spied(mock, {
    add_folder: async () => {
      throw {
        kind: "invalid_input",
        message: "C:\\x lies in an excluded folder; take the exclusion off first",
      } satisfies ApiError;
    },
  });
  await ready();
  await fireEvent.click(screen.getByRole("button", { name: "Ordner anmelden" }));
  await screen.findByText("Der Ordner ließ sich nicht anmelden.");
  expect(
    (screen.getByRole("button", { name: "Ordner anmelden" }) as HTMLButtonElement).disabled,
  ).toBe(false);
});

test("L04 L14 „Unterordner ausschließen …“: the dialog for exclude, opened in the folder", async () => {
  const mock = await fresh();
  const calls = spied(mock);
  await ready();
  await addProjects(mock);
  await fireEvent.click(
    within(card(PROJECTS)).getByRole("button", { name: "Unterordner ausschließen …" }),
  );
  await waitFor(() => expect(calls.exclude).toHaveLength(1));
  expect(calls.pick_folder!.at(-1)).toEqual({ purpose: "exclude", start: PROJECTS });
  expect(calls.exclude![0]).toEqual({ path: `${PROJECTS}\\Protokolle` });
  await waitFor(() => expect(screen.queryByText("Protokoll März.docx")).toBeNull());
});

test("L06 an unreachable folder: warning card, its documents stay, category, details, „Erneut prüfen“", async () => {
  const mock = await fresh({ scenarios: ["folder-unreachable"] });
  const calls = spied(mock);
  await ready();
  const nas = card(NAS);
  expect(nas.classList.contains("warning")).toBe(true);
  expect(nas.textContent).toContain(
    "Seine 5 Dokumente bleiben durchsuchbar. Die App prüft jede Minute, ob er wieder da ist.",
  );
  expect(nas.textContent).toContain("Nicht erreichbar oder kein Zugriff");
  const details = within(nas).getByRole("button", { name: "Details" });
  await fireEvent.click(details);
  expect(within(nas).getByText(/the network path was not found/)).toBeTruthy();
  mock.disk.setReachable(NAS, true);
  await fireEvent.click(within(nas).getByRole("button", { name: "Erneut prüfen" }));
  await waitFor(() => expect(card(NAS).classList.contains("warning")).toBe(false));
  expect(within(card(NAS)).getByText("Aktuell")).toBeTruthy();
  expect(calls.sync![0]).toMatchObject({ mode: "normal" });
});

test("L06 L29 a folder that is missing or a file has its own sentence", async () => {
  const mock = await fresh();
  const folders: LibraryScope["folders"] = [
    { path: "C:\\Ablage", status: { type: "unavailable", kind: "not_found", message: "gone" } },
    {
      path: "C:\\liste.txt",
      status: { type: "unavailable", kind: "invalid_input", message: "file" },
    },
  ];
  spied(mock, { get_scope: async () => ({ folders, excluded: [] }) });
  await ready();
  expect(card("C:\\Ablage").textContent).toContain("Den Ordner gibt es nicht (mehr)");
  expect(card("C:\\liste.txt").textContent).toContain("Der Pfad ist eine Datei, kein Ordner.");
});

test("L07 „Abmelden“ asks in the card with the number, keeps the focus on the safe choice, Escape keeps it", async () => {
  const mock = await fresh({ scenarios: ["folder-unreachable"] });
  const calls = spied(mock);
  await ready();
  const nas = card(NAS);
  await fireEvent.click(within(nas).getByRole("button", { name: "Abmelden" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(nas.textContent).toContain(`„${NAS}“ abmelden?`);
  expect(nas.textContent).toContain("5 Dokumente verschwinden aus der Bibliothek");
  expect(nas.textContent).toContain("Die Dateien auf der Platte bleiben");
  expect(nas.textContent).toContain("Lass ihn besser angemeldet");
  const keep = within(nas).getByRole("button", { name: "Angemeldet lassen" });
  await waitFor(() => expect(document.activeElement).toBe(keep));
  await fireEvent.keyDown(keep, { key: "Escape" });
  expect(within(nas).queryByRole("button", { name: "Angemeldet lassen" })).toBeNull();
  expect(calls.remove_folder).toBeUndefined();
  // Now really: the card and its documents go without reloading.
  await fireEvent.click(within(nas).getByRole("button", { name: "Abmelden" }));
  const remove = within(nas).getAllByRole("button", { name: "Abmelden" }).at(-1)!;
  await fireEvent.click(remove);
  await fireEvent.click(remove);
  await waitFor(() => expect(screen.queryByRole("article", { name: NAS })).toBeNull());
  expect(calls.remove_folder).toEqual([{ path: NAS }]);
  expect(screen.queryByText("Altakten.pdf")).toBeNull();
  await waitFor(() => expect(document.activeElement?.textContent).toBe("Ordner anmelden"));
});

test("L07 the number leaves out the documents a nested watched folder keeps", async () => {
  const mock = await fresh();
  const documents = [
    record("C:\\Ablage\\a.pdf", { type: "indexed", chunks: 1 }),
    record("C:\\Ablage\\Sub\\b.pdf", { type: "indexed", chunks: 1 }),
    record("C:\\Ablage\\Sub\\c.pdf", { type: "indexed", chunks: 1 }),
  ];
  const folders: LibraryScope["folders"] = [
    { path: "C:\\Ablage", status: { type: "available" } },
    { path: "C:\\Ablage\\Sub", status: { type: "available" } },
  ];
  spied(mock, {
    list_documents: async () => documents,
    get_scope: async () => ({ folders, excluded: [] }),
  });
  await ready();
  const outer = card("C:\\Ablage");
  expect(outer.textContent).toContain("3 Dokumente");
  await fireEvent.click(within(outer).getByRole("button", { name: "Abmelden" }));
  expect(outer.textContent).toContain("1 Dokument verschwindet aus der Bibliothek");
  await fireEvent.click(within(outer).getByRole("button", { name: "Angemeldet lassen" }));
  const inner = card("C:\\Ablage\\Sub");
  await fireEvent.click(within(inner).getByRole("button", { name: "Abmelden" }));
  expect(inner.textContent).toContain("0 Dokumente verschwinden aus der Bibliothek");
});

test("L08 „Fehlgeschlagen (n)“: name, folder, sentence, details, exclude; one „Erneut versuchen“ for all", async () => {
  const mock = await fresh({ scenarios: ["ingest-error"] });
  const calls = spied(mock);
  await ready();
  const failed = section("Fehlgeschlagen (1)");
  const toggle = within(failed).getByRole("button", { name: "Fehlgeschlagen (1)" });
  expect(toggle.getAttribute("aria-expanded")).toBe("true");
  const item = within(failed).getByRole("listitem");
  expect(item.textContent).toContain("defekt.pdf");
  expect(item.textContent).toContain("Ordner: C:\\Ablage");
  expect(item.textContent).toContain("Inhalt passt nicht zur Dateiendung");
  await fireEvent.click(within(item).getByRole("button", { name: "Details" }));
  expect(within(item).getByText(/invalid cross-reference table/)).toBeTruthy();
  expect(within(item).getByRole("button", { name: "Ausschließen" })).toBeTruthy();
  expect(within(failed).getAllByRole("button", { name: "Erneut versuchen" })).toHaveLength(1);
  const retry = within(failed).getByRole("button", { name: "Erneut versuchen" });
  await fireEvent.click(retry);
  await fireEvent.click(retry);
  await waitFor(() => expect(calls.sync).toHaveLength(1));
  expect(calls.sync![0]).toMatchObject({ mode: "retry_failed" });
  // Still broken after the run; the list is current without reloading.
  await waitFor(() => expect(calls.list_documents!.length).toBeGreaterThan(1));
  expect(section("Fehlgeschlagen (1)")).toBeTruthy();
});

test("L08 L29 a file whose content is only online: read error with the way out, the text behind Details", async () => {
  const mock = await fresh();
  const documents = [
    ...(await mock.api.list_documents()),
    record("C:\\Ablage\\online.docx", {
      type: "failed",
      kind: "io",
      message: "file content is only available online",
    }),
  ];
  spied(mock, { list_documents: async () => documents });
  await ready();
  const item = within(section("Fehlgeschlagen (1)")).getByRole("listitem");
  const sentence = within(item).getByText(/ließ sich nicht lesen/);
  expect(sentence.textContent).toContain("bei jedem Abgleich von selbst erneut");
  expect(sentence.textContent).toContain("geöffnet oder gesperrt");
  expect(sentence.textContent).toContain("Zugriff");
  expect(sentence.textContent).toContain("nur online");
  expect(sentence.textContent).toContain("Immer auf diesem Gerät behalten");
  expect(sentence.textContent).not.toContain("available online");
});

test("L09 „Ausgeschlossen (n)“ with full path and „Wieder aufnehmen“; notes of removed exclusions with „Verstanden“", async () => {
  const mock = await fresh({ scenarios: ["exclusion-removed-at-start"] });
  await mock.whenIdle();
  await mock.api.exclude({ path: "C:\\Ablage\\notizen.md" });
  const calls = spied(mock);
  // The shell reads the note dropped before it listened (list_removed_exclusions).
  await vi.waitFor(async () => expect(await mock.api.list_removed_exclusions()).toHaveLength(1));
  const stopAgain = await startStatus();
  await ready();
  const excluded = section("Ausgeschlossen (1)");
  const note = within(excluded).getByText(
    "Ausschluss entfernt, den Pfad gibt es nicht mehr: C:\\Ablage\\Alt",
  );
  const toggle = within(excluded).getByRole("button", { name: "Ausgeschlossen (1)" });
  expect(toggle.getAttribute("aria-expanded")).toBe("false");
  await fireEvent.click(toggle);
  expect(within(excluded).getByText("C:\\Ablage\\notizen.md")).toBeTruthy();
  await fireEvent.click(within(excluded).getByRole("button", { name: "Wieder aufnehmen" }));
  await waitFor(() => expect(calls.include).toEqual([{ path: "C:\\Ablage\\notizen.md" }]));
  await waitFor(() =>
    expect(within(section("Ausgeschlossen (0)")).getByText("Nichts ausgeschlossen.")).toBeTruthy(),
  );
  await fireEvent.click(within(note.parentElement!).getByRole("button", { name: "Verstanden" }));
  await waitFor(() => expect(removedExclusions.paths).toEqual([]));
  expect(await mock.api.list_removed_exclusions()).toEqual([]);
  // The document comes back with the next run.
  await waitFor(() => expect(card("C:\\Ablage").textContent).toContain("7 Dokumente"));
  stopAgain();
});

test("L10 sections collapse; problems are open; an empty library explains and offers „Ordner anmelden“", async () => {
  const mock = await fresh({ scenarios: ["folder-unreachable", "ingest-error"] });
  await ready();
  for (const name of ["Ordner", "Fehlgeschlagen (1)"]) {
    const toggle = within(section(name)).getByRole("button", { name });
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    await fireEvent.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
  }
  // Empty: no folder, no document.
  await mock.api.remove_folder({ path: "C:\\Ablage" });
  await mock.api.remove_folder({ path: NAS });
  await mock.whenIdle();
  await screen.findByRole("heading", { level: 2, name: "Noch keine Dokumente" });
  expect(screen.getByText(/Melde einen Ordner an/)).toBeTruthy();
  expect(screen.getByRole("button", { name: "Ordner anmelden" })).toBeTruthy();
  expect(screen.queryByRole("heading", { name: "Dokumente" })).toBeNull();
});

test("L11 groups by folder and subfolder; healthy groups are collapsed and say so; groups with errors are open", async () => {
  const mock = await fresh({ scenarios: ["ingest-error"] });
  await ready();
  await addProjects(mock);
  const list = section("Dokumente");
  const toggles = [...list.querySelectorAll<HTMLButtonElement>(".group .toggle")];
  const texts = toggles.map((t) => t.textContent?.replace(/\s+/g, " ").trim());
  // C:\Ablage holds defekt.pdf (failed): open; Projekte has defekt.pdf too: open; Protokolle healthy.
  expect(texts).toEqual([
    "Im Ordner selbst 8 Dokumente",
    "Im Ordner selbst 3 Dokumente",
    "Protokolle 2 Dokumente, alle eingelesen",
  ]);
  expect(toggles.map((t) => t.getAttribute("aria-expanded"))).toEqual(["true", "true", "false"]);
  expect(
    within(list)
      .getAllByRole("heading", { level: 3 })
      .map((h) => h.textContent?.replace(/\s+/g, " ").trim()),
  ).toEqual(["C:\\Ablage 8 Dokumente", `${PROJECTS} 5 Dokumente`]);
  await fireEvent.click(toggles[2]);
  expect(toggles[2].getAttribute("aria-expanded")).toBe("true");
  expect(within(list).getByText("Protokoll April.docx")).toBeTruthy();
});

test("L11 L31 documents outside every folder form their own group", async () => {
  const mock = await fresh();
  const documents = [
    record("C:\\Ablage\\a.pdf", { type: "indexed", chunks: 1 }),
    record("D:\\Weg\\b.pdf", { type: "indexed", chunks: 1 }),
  ];
  spied(mock, { list_documents: async () => documents });
  await ready();
  await openGroups();
  const outside = screen.getByRole("region", { name: "Außerhalb der angemeldeten Ordner" });
  expect(within(outside).getByText("b.pdf")).toBeTruthy();
  // Not offered for exclusion: not in a watched folder (ADR 0085).
  await openMenu("b.pdf");
  expect(screen.queryByRole("menuitem", { name: "Diese Datei ausschließen" })).toBeNull();
});

test("L12 a row: the name, the full path as its description, the state with word and stage", async () => {
  const mock = await fresh();
  await ready();
  await openGroups();
  const name = screen.getByRole("button", { name: "pruefordnung.pdf" });
  const description = document.getElementById(name.getAttribute("aria-describedby")!);
  expect(description?.textContent).toBe("C:\\Ablage\\pruefordnung.pdf");
  const row = name.closest("li")!;
  expect(row.textContent).toContain("Eingelesen");
  const path = "C:\\Ablage\\pruefordnung.pdf";
  const stages: [string, string][] = [
    ["queued", "Wartet"],
    ["parsing", "Liest ein: wird gelesen"],
    ["chunking", "Liest ein: wird zerlegt"],
    ["embedding", "Liest ein: Suchmodell rechnet"],
    ["indexing", "Liest ein: wird gespeichert"],
  ];
  for (const [type, word] of stages) {
    mock.emit("ingest_progress", {
      op: "probe",
      event: { path, status: { type } as never, completed: 0, total: 2, size_bytes: null },
      waiting: null,
    });
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: "pruefordnung.pdf" }).closest("li")!.textContent,
      ).toContain(word),
    );
  }
  mock.emit("ingest_finished", { op: "probe" });
  await waitFor(() =>
    expect(
      screen.getByRole("button", { name: "pruefordnung.pdf" }).closest("li")!.textContent,
    ).toContain("Eingelesen"),
  );
});

test("L13 search over name and path without case and normal form; filters with numbers; a sentence without hits", async () => {
  const mock = await fresh({ scenarios: ["ingest-error"] });
  await ready();
  await addProjects(mock);
  const list = section("Dokumente");
  const filter = (name: RegExp) => within(list).getByRole("button", { name });
  expect(filter(/^Alle/).textContent).toBe("Alle 13");
  expect(filter(/^Eingelesen/).textContent).toBe("Eingelesen 11");
  expect(filter(/^In Arbeit/).textContent).toBe("In Arbeit 0");
  expect(filter(/^Fehler/).textContent).toBe("Fehler 2");
  const all = await mock.api.list_documents();
  expect(all).toHaveLength(13);
  expect(all.filter((d) => d.status.type === "failed")).toHaveLength(2);
  const search = within(list).getByRole("searchbox", { name: "Dokumente durchsuchen" });
  // "März" in NFD, upper case.
  await fireEvent.input(search, { target: { value: "PROTOKOLL MA\u0308RZ" } });
  await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(1));
  expect(within(list).getByText("Protokoll März.docx")).toBeTruthy();
  // The group with the hit is open although it is healthy.
  expect(
    within(list)
      .getByRole("button", { name: /Protokolle/ })
      .getAttribute("aria-expanded"),
  ).toBe("true");
  // By path.
  await fireEvent.input(search, { target: { value: "dokumente\\projekte" } });
  await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(5));
  await fireEvent.input(search, { target: { value: "gibt es nicht" } });
  await within(list).findByText("Kein Dokument passt zu Suche und Filter.");
  await fireEvent.input(search, { target: { value: "" } });
  await fireEvent.click(filter(/^Fehler/));
  expect(filter(/^Fehler/).getAttribute("aria-pressed")).toBe("true");
  await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(2));
  expect(within(list).getAllByText("defekt.pdf")).toHaveLength(2);
});

test("L13 names and paths in NFD are found by a search in NFC", async () => {
  const mock = await fresh();
  // "Grüße" in the name and "März" in the path, both in NFD as a file system may give them.
  const documents = [
    record("C:\\Ablage\\Gru\u0308\u00dfe.pdf", { type: "indexed", chunks: 1 }),
    record("C:\\Ablage\\Ma\u0308rz\\plan.pdf", { type: "indexed", chunks: 1 }),
    record("C:\\Ablage\\anderes.pdf", { type: "indexed", chunks: 1 }),
  ];
  spied(mock, { list_documents: async () => documents });
  await ready();
  const list = section("Dokumente");
  const search = within(list).getByRole("searchbox", { name: "Dokumente durchsuchen" });
  const hits = () =>
    within(list)
      .queryAllByRole("listitem")
      .map((li) => li.textContent ?? "");
  // The queries in NFC, with other case.
  await fireEvent.input(search, { target: { value: "GR\u00dc\u00dfE" } });
  await waitFor(() => expect(hits()).toHaveLength(1));
  expect(hits()[0]).toContain("Gru\u0308\u00dfe.pdf");
  await fireEvent.input(search, { target: { value: "M\u00e4rz\\Plan" } });
  await waitFor(() => expect(hits()).toHaveLength(1));
  expect(hits()[0]).toContain("plan.pdf");
});

test("L13 a large group shows 100 rows; „weitere zeigen“ adds 100 at a time until all are there", async () => {
  const mock = await fresh();
  const documents = Array.from({ length: 250 }, (_, i) =>
    record(`C:\\Ablage\\Stapel\\akte-${String(i).padStart(3, "0")}.pdf`, {
      type: "indexed",
      chunks: 1,
    }),
  );
  spied(mock, { list_documents: async () => documents });
  await ready();
  await openGroups();
  const list = section("Dokumente");
  const more = () => within(list).queryByRole("button", { name: /weiteres? Dokumente? zeigen$/ });
  await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(100));
  expect(more()?.textContent).toBe("150 weitere Dokumente zeigen");
  await fireEvent.click(more()!);
  await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(200));
  expect(more()?.textContent).toBe("50 weitere Dokumente zeigen");
  await fireEvent.click(more()!);
  await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(250));
  expect(more()).toBeNull();
  expect(within(list).getByText("akte-249.pdf")).toBeTruthy();
});

test("L14 L34 L35 excluding a file: at once, no question, the rows go, „Rückgängig“ with the focus", async () => {
  const mock = await fresh();
  const calls = spied(mock);
  await ready();
  await openGroups();
  const menu = await openMenu("notizen.md");
  await fireEvent.click(within(menu).getByRole("menuitem", { name: "Diese Datei ausschließen" }));
  await waitFor(() => expect(calls.exclude).toEqual([{ path: "C:\\Ablage\\notizen.md" }]));
  expect(screen.queryByRole("dialog")).toBeNull();
  await waitFor(() => expect(screen.queryByRole("button", { name: "notizen.md" })).toBeNull());
  const line = screen.getByRole("group", { name: "Ausschluss rückgängig machen" });
  const text = "„notizen.md“ ausgeschlossen. Die Datei bleibt im Ordner.";
  expect(line.textContent).toContain(text);
  // Announced through the live region that was there before (L35).
  const status = screen.getByRole("status");
  expect(status.textContent).toBe(text);
  const undo = within(line).getByRole("button", { name: "Rückgängig" });
  await waitFor(() => expect(document.activeElement).toBe(undo));
  await fireEvent.click(undo);
  await waitFor(() => expect(calls.include).toEqual([{ path: "C:\\Ablage\\notizen.md" }]));
  expect(screen.queryByRole("group", { name: "Ausschluss rückgängig machen" })).toBeNull();
  expect(screen.getByRole("status")).toBe(status);
  expect(status.textContent).toBe("");
  expect(document.activeElement?.textContent).toBe("Dokumente");
  // It comes back with the next run.
  await waitFor(() => expect(screen.getByRole("button", { name: "notizen.md" })).toBeTruthy());
});

test("L14 excluding a subfolder names the number of documents", async () => {
  const mock = await fresh();
  const calls = spied(mock);
  await ready();
  await addProjects(mock);
  await openGroups();
  const menu = await openMenu("Protokoll März.docx");
  await fireEvent.click(
    within(menu).getByRole("menuitem", {
      name: "Unterordner „Protokolle“ ausschließen (2 Dokumente)",
    }),
  );
  await waitFor(() => expect(calls.exclude).toEqual([{ path: `${PROJECTS}\\Protokolle` }]));
  expect(screen.getByRole("group", { name: "Ausschluss rückgängig machen" }).textContent).toContain(
    "Unterordner „Protokolle“ ausgeschlossen, 2 Dokumente.",
  );
  expect(screen.getByRole("status").textContent).toContain("2 Dokumente");
  expect(screen.queryByText("Protokoll April.docx")).toBeNull();
});

test("L14 the exclusion stays and can be taken back in „Ausgeschlossen“ (the time of „Rückgängig“: UndoBar.test.ts)", async () => {
  await fresh();
  await ready();
  await openGroups();
  const menu = await openMenu("notizen.md");
  await fireEvent.click(within(menu).getByRole("menuitem", { name: "Diese Datei ausschließen" }));
  await screen.findByRole("group", { name: "Ausschluss rückgängig machen" });
  const excluded = section("Ausgeschlossen (1)");
  await fireEvent.click(within(excluded).getByRole("button", { name: "Ausgeschlossen (1)" }));
  expect(within(excluded).getByText("C:\\Ablage\\notizen.md")).toBeTruthy();
  expect(within(excluded).getByRole("button", { name: "Wieder aufnehmen" })).toBeTruthy();
});

test("L15 show in the document, open the file, show it in its folder; a refusal at the row", async () => {
  const mock = await fresh();
  let missing = false;
  spied(mock, {
    open_document: async (args) => {
      if (missing) throw { kind: "not_found", message: `document ${args.id}` } satisfies ApiError;
      return mock.api.open_document(args);
    },
  });
  navigate("library");
  await ready();
  await openGroups();
  const records = await mock.api.list_documents();
  const budget = records.find((r) => r.path.endsWith("budget.xlsx"))!;
  let menu = await openMenu("budget.xlsx");
  await fireEvent.click(within(menu).getByRole("menuitem", { name: "Im Dokument zeigen" }));
  expect(evidence.target).toEqual({
    document: budget.id,
    anchors: [],
    contentHash: budget.content_hash,
    number: null,
    kind: null,
  });
  expect(navigation.route).toBe("chat");
  navigate("library");
  menu = await openMenu("budget.xlsx");
  await fireEvent.click(within(menu).getByRole("menuitem", { name: "Datei öffnen" }));
  await waitFor(() => expect(mock.opened.at(-1)).toMatchObject({ action: "open", id: budget.id }));
  menu = await openMenu("budget.xlsx");
  await fireEvent.click(within(menu).getByRole("menuitem", { name: "Im Ordner zeigen" }));
  await waitFor(() =>
    expect(mock.opened.at(-1)).toMatchObject({ action: "reveal", id: budget.id }),
  );
  // A click on the name shows it in the document view as well.
  evidence.setSources([]);
  await fireEvent.click(screen.getByRole("button", { name: "budget.xlsx" }));
  expect(evidence.target?.document).toBe(budget.id);
  missing = true;
  navigate("library");
  menu = await openMenu("budget.xlsx");
  await fireEvent.click(within(menu).getByRole("menuitem", { name: "Datei öffnen" }));
  await screen.findByText("Das Dokument steht nicht mehr in der Bibliothek.");
});

test("L16 a new error during ingestion brings no extra notice", async () => {
  const mock = await fresh();
  await ready();
  const observed: string[] = [];
  const observer = new MutationObserver(() => {
    if (
      document.querySelector(
        '[role="alert"], [role="alertdialog"], dialog, [aria-live="assertive"]',
      )
    ) {
      observed.push("notice");
    }
  });
  observer.observe(document.body, { subtree: true, childList: true, attributes: true });
  await fireEvent.click(screen.getByRole("button", { name: "Ordner anmelden" }));
  await mock.whenIdle();
  await waitFor(() =>
    expect(within(section(/Fehlgeschlagen/)).getByText("defekt.pdf")).toBeTruthy(),
  );
  observer.disconnect();
  expect(observed).toEqual([]);
  expect(screen.getByRole("status").textContent).toBe("");
});

test("L29 every category at a file and at a folder has a sentence in German and English, never the raw kind", async () => {
  for (const language of ["de", "en"] as const) {
    const mock = await fresh({ language });
    const documents = ERROR_KINDS.map((kind) =>
      record(`C:\\Ablage\\${kind}.pdf`, { type: "failed", kind, message: `technical ${kind}` }),
    );
    const folders: LibraryScope["folders"] = ERROR_KINDS.map((kind) => ({
      path: `C:\\Ablage\\${kind}`,
      status: { type: "unavailable", kind, message: `technical ${kind}` },
    }));
    spied(mock, {
      list_documents: async () => documents,
      get_scope: async () => ({
        folders: [{ path: "C:\\Ablage", status: { type: "available" } }, ...folders],
        excluded: [],
      }),
    });
    const view = render(Library);
    await screen.findByRole("heading", {
      level: 2,
      name: language === "de" ? "Dokumente" : "Documents",
    });
    // `cancelled` is no error and has its own test (K5 below).
    const kinds = ERROR_KINDS.filter((kind) => kind !== "cancelled");
    const failed = section(
      language === "de" ? `Fehlgeschlagen (${kinds.length})` : `Failed (${kinds.length})`,
    );
    const items = within(failed).getAllByRole("listitem");
    expect(items).toHaveLength(kinds.length);
    items.forEach((item, i) => {
      const sentence = item.querySelectorAll("p")[2].textContent!;
      expect(sentence.length, `${language} file ${kinds[i]}`).toBeGreaterThan(20);
      expect(kinds).not.toContain(sentence);
      expect(sentence).not.toMatch(/library\.|_/);
      if (language === "en") expect(sentence).not.toMatch(/[äöüß]/);
    });
    for (const kind of kinds) {
      const folder = screen.getByRole("article", { name: `C:\\Ablage\\${kind}` });
      const sentence = folder.querySelectorAll("p")[3].textContent!;
      expect(sentence.length, `${language} folder ${kind}`).toBeGreaterThan(15);
      expect(sentence).not.toBe(kind);
      expect(sentence).not.toMatch(/library\.|_/);
    }
    view.unmount();
  }
  i18n.language = "de";
});

test("L09 two removed exclusions: „Verstanden“ acknowledges only its own path", async () => {
  const mock = await fresh();
  const calls = spied(mock);
  for (const path of ["C:\\Ablage\\Alt", "C:\\Ablage\\Entwürfe"]) {
    mock.emit("scope_changed", { op: null, event: { type: "exclusion_removed", path } });
  }
  expect(removedExclusions.paths).toEqual(["C:\\Ablage\\Alt", "C:\\Ablage\\Entwürfe"]);
  await ready();
  const note = screen.getByText(
    "Ausschluss entfernt, den Pfad gibt es nicht mehr: C:\\Ablage\\Entwürfe",
  );
  await fireEvent.click(within(note.parentElement!).getByRole("button", { name: "Verstanden" }));
  await waitFor(() => expect(removedExclusions.paths).toEqual(["C:\\Ablage\\Alt"]));
  expect(calls.acknowledge_removed_exclusions).toEqual([{ paths: ["C:\\Ablage\\Entwürfe"] }]);
  expect(
    screen.getByText("Ausschluss entfernt, den Pfad gibt es nicht mehr: C:\\Ablage\\Alt"),
  ).toBeTruthy();
  expect(screen.queryByText(/C:\\Ablage\\Entwürfe/)).toBeNull();
});

test("L30 a double click on „Abmelden“ while the first call runs deregisters once", async () => {
  const mock = await fresh({ scenarios: ["folder-unreachable"] });
  let release = () => {};
  const gate = new Promise<void>((resolve) => (release = resolve));
  const calls = spied(mock, {
    remove_folder: async (args) => {
      await gate;
      return mock.api.remove_folder(args);
    },
  });
  await ready();
  const nas = card(NAS);
  await fireEvent.click(within(nas).getByRole("button", { name: "Abmelden" }));
  const confirm = within(nas).getAllByRole("button", { name: "Abmelden" }).at(-1)!;
  await fireEvent.click(confirm);
  await fireEvent.click(confirm);
  expect(calls.remove_folder).toHaveLength(1);
  release();
  await waitFor(() => expect(screen.queryByRole("article", { name: NAS })).toBeNull());
  expect(calls.remove_folder).toHaveLength(1);
});

test("L29 a cancelled file or folder check is never shown as an error", async () => {
  const mock = await fresh();
  const documents = [
    record("C:\\Ablage\\a.pdf", { type: "indexed", chunks: 1 }),
    record("C:\\Ablage\\b.pdf", {
      type: "failed",
      kind: "cancelled",
      message: "operation cancelled",
    }),
  ];
  const folders: LibraryScope["folders"] = [
    { path: "C:\\Ablage", status: { type: "available" } },
    {
      path: "D:\\Abgebrochen",
      status: { type: "unavailable", kind: "cancelled", message: "operation cancelled" },
    },
  ];
  spied(mock, {
    list_documents: async () => documents,
    get_scope: async () => ({ folders, excluded: [] }),
  });
  await ready();
  expect(screen.queryByRole("region", { name: /Fehlgeschlagen/ })).toBeNull();
  const list = section("Dokumente");
  expect(within(list).getByRole("button", { name: /^Fehler/ }).textContent).toBe("Fehler 0");
  expect(within(list).getByRole("button", { name: /^In Arbeit/ }).textContent).toBe("In Arbeit 1");
  await openGroups();
  const row = screen.getByRole("button", { name: "b.pdf" }).closest("li")!;
  expect(row.textContent).toContain("Wartet");
  expect(row.textContent).not.toContain("Fehler");
  const folder = card("D:\\Abgebrochen");
  expect(folder.textContent).toContain("Noch nicht geprüft");
  expect(folder.classList.contains("warning")).toBe(false);
  expect(document.body.textContent).not.toMatch(/cancelled|abgebrochen\.|unterbrochen/i);
});

test("L30 refusals stand at the place and stay repeatable; double clicks start once", async () => {
  const mock = await fresh({ scenarios: ["folder-unreachable"] });
  let refuse = true;
  let release = () => {};
  const gate = new Promise<void>((resolve) => (release = resolve));
  const calls = spied(mock, {
    sync: async (args) => {
      if (refuse) {
        // Refused only after both clicks, so the second one comes while the first runs.
        await gate;
        throw { kind: "index", message: "index error: locked" } satisfies ApiError;
      }
      return mock.api.sync(args);
    },
    include: async () => {
      throw { kind: "io", message: "store is read-only" } satisfies ApiError;
    },
  });
  await ready();
  const nas = card(NAS);
  const check = within(nas).getByRole("button", { name: "Erneut prüfen" });
  await fireEvent.click(check);
  await fireEvent.click(check);
  release();
  await within(nas).findByText("Die Prüfung ließ sich nicht starten.");
  expect(calls.sync).toHaveLength(1);
  refuse = false;
  await fireEvent.click(within(card(NAS)).getByRole("button", { name: "Erneut prüfen" }));
  await waitFor(() => expect(calls.sync).toHaveLength(2));
  await mock.api.exclude({ path: "C:\\Ablage\\notizen.md" });
  mock.emit("settings_changed", await mock.api.get_settings());
  const excluded = await screen.findByRole("region", { name: "Ausgeschlossen (1)" });
  await fireEvent.click(within(excluded).getByRole("button", { name: "Ausgeschlossen (1)" }));
  await fireEvent.click(within(excluded).getByRole("button", { name: "Wieder aufnehmen" }));
  await within(excluded).findByText("Der Eintrag ließ sich nicht wieder aufnehmen.");
  expect(within(excluded).getByRole("button", { name: "Wieder aufnehmen" })).toBeTruthy();
});

test("L31 unexpected data breaks nothing and every state shows a text", async () => {
  const mock = await fresh();
  const long = "T".repeat(10_000);
  const documents = [
    record(
      "C:\\Ablage\\a.pdf",
      { type: "indexed", chunks: 1 },
      { title: null, size_bytes: null, modified_at: null },
    ),
    record("C:\\Ablage\\b.pdf", { type: "queued" }, { title: long }),
    record("D:\\Weg\\c.pdf", { type: "indexed", chunks: 1 }),
  ];
  const folders: LibraryScope["folders"] = [
    { path: "C:\\Ablage", status: { type: "unknown" } },
    { path: "E:\\Leer", status: { type: "available" } },
  ];
  spied(mock, {
    list_documents: async () => documents,
    get_scope: async () => ({ folders, excluded: [] }),
  });
  await ready();
  expect(within(card("C:\\Ablage")).getByText("Noch nicht geprüft")).toBeTruthy();
  expect(card("E:\\Leer").textContent).toContain("0 Dokumente");
  await openGroups();
  expect(screen.getByRole("button", { name: "b.pdf" }).closest("li")!.textContent).toContain(
    "Wartet",
  );
  expect(screen.getByText("Außerhalb der angemeldeten Ordner")).toBeTruthy();
  // Empty lists.
  spied(mock, {
    list_documents: async () => [],
    get_scope: async () => ({ folders, excluded: [] }),
  });
  mock.emit("settings_changed", await mock.api.get_settings());
  await mock.api.sync({ op: "x", mode: "normal" });
  await screen.findByText(
    "Noch keine Dokumente. Sie erscheinen, sobald die angemeldeten Ordner eingelesen sind.",
  );
});

test("L32 paths, titles and messages from the backend are shown as text, never as HTML", async () => {
  const mock = await fresh();
  const evil = "<img src=x onerror=alert(1)><script>alert(2)</script>";
  const documents = [
    record(
      `C:\\Ablage\\${evil}.pdf`,
      { type: "failed", kind: "parse", message: evil },
      { title: evil },
    ),
  ];
  const folders: LibraryScope["folders"] = [
    { path: "C:\\Ablage", status: { type: "available" } },
    { path: `\\\\${evil}`, status: { type: "unavailable", kind: "io", message: evil } },
  ];
  spied(mock, {
    list_documents: async () => documents,
    get_scope: async () => ({ folders, excluded: [`C:\\Ablage\\${evil}`] }),
  });
  await ready();
  await openGroups();
  expect(screen.getAllByText(`${evil}.pdf`).length).toBeGreaterThan(0);
  expect(screen.getAllByText(evil).length).toBeGreaterThan(0);
  expect(document.querySelector("img, script")).toBeNull();
});

test("L34 the row menu: arrows choose, Escape closes and gives the focus back to its button", async () => {
  await fresh();
  await ready();
  await openGroups();
  const button = screen.getByRole("button", { name: "Aktionen für notizen.md" });
  expect(button.getAttribute("aria-haspopup")).toBe("menu");
  await fireEvent.click(button);
  expect(button.getAttribute("aria-expanded")).toBe("true");
  const items = within(screen.getByRole("menu")).getAllByRole("menuitem");
  await waitFor(() => expect(document.activeElement).toBe(items[0]));
  await fireEvent.keyDown(items[0], { key: "ArrowDown" });
  expect(document.activeElement).toBe(items[1]);
  await fireEvent.keyDown(items[1], { key: "End" });
  expect(document.activeElement).toBe(items.at(-1));
  await fireEvent.keyDown(items.at(-1)!, { key: "ArrowDown" });
  expect(document.activeElement).toBe(items[0]);
  await fireEvent.keyDown(items[0], { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
  await waitFor(() => expect(document.activeElement).toBe(button));
});

test("L03 subscriptions end with the library: mounted and removed five times", async () => {
  const mock = await fresh();
  const active = new Map<EventName, number>();
  const calls: string[] = [];
  const listen = mock.listen.bind(mock);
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
    const view = render(Library);
    await screen.findByRole("heading", { level: 2, name: "Dokumente" });
    view.unmount();
  }
  render(Library).unmount();
  await settle();
  expect([...active.values()].every((n) => n === 0)).toBe(true);
  calls.length = 0;
  mock.emit("ingest_progress", {
    op: null,
    event: {
      path: "C:\\Ablage\\x.md",
      status: { type: "queued" },
      completed: 0,
      total: 1,
      size_bytes: null,
    },
    waiting: null,
  });
  mock.emit("ingest_finished", { op: null });
  mock.emit("scope_changed", {
    op: null,
    event: { type: "folder_available", folder: "C:\\Ablage" },
  });
  mock.emit("settings_changed", await mock.api.get_settings());
  expect(calls).toEqual([]);
});

test("L39 with English the library is English throughout", async () => {
  await fresh({ language: "en", scenarios: ["folder-unreachable", "ingest-error"] });
  render(Library);
  await screen.findByRole("heading", { level: 2, name: "Documents" });
  await openGroups();
  await fireEvent.click(screen.getByRole("button", { name: "Excluded (0)" }));
  const text = (document.body.textContent ?? "").replace(/C:\\Ablage\S*|\\\\nas\\\S*/g, "");
  expect(text.match(/.{0,40}[äöüÄÖÜß„].{0,40}/)?.[0] ?? "").toBe("");
  expect(text).toContain("Its 5 documents stay searchable.");
  i18n.language = "de";
});

test("L29 the kinds in the test are all the kinds there are", () => {
  const all: Record<ErrorKind, true> = {
    cancelled: true,
    not_found: true,
    unsupported_format: true,
    invalid_input: true,
    parse: true,
    chunk: true,
    model: true,
    embedding_mismatch: true,
    index: true,
    network: true,
    storage_full: true,
    checksum_mismatch: true,
    model_missing: true,
    generator: true,
    store: true,
    resource_busy: true,
    config: true,
    io: true,
  };
  expect([...ERROR_KINDS].sort()).toEqual(Object.keys(all).sort());
});

// ADR 0328: how far a file is, kept over a change of view and a reload, and the line of
// the whole run.

const HANDBOOK = `${PROJECTS}\\Handbuch Kühlzelle.pdf`;
const rowOf = (name: string) => screen.getByRole("button", { name }).closest("li")!;

/** Sends one `ingest_progress` of the run `probe` about the fixture PDF. */
function probe(
  mock: Awaited<ReturnType<typeof fresh>>,
  status: DocumentRecord["status"] | Record<string, unknown>,
  waiting: "thorough" | null = null,
) {
  mock.emit("ingest_progress", {
    op: "probe",
    event: {
      path: "C:\\Ablage\\pruefordnung.pdf",
      status: status as never,
      completed: 0,
      total: 2,
      size_bytes: 4_800_000,
    },
    waiting,
  });
}

test("L58 a row says how far the file is: page x of y, chunks, with a bar", async () => {
  const mock = await fresh();
  await ready();
  await openGroups();
  probe(mock, { type: "parsing", progress: { done: 1234, total: 22654, unit: "pages" } });
  await waitFor(() =>
    expect(rowOf("pruefordnung.pdf").textContent).toContain("Liest Seite 1.234 von 22.654"),
  );
  const bar = within(rowOf("pruefordnung.pdf")).getByRole("progressbar", {
    name: "Fortschritt von pruefordnung.pdf",
  });
  expect(bar.getAttribute("aria-valuenow")).toBe("1234");
  expect(bar.getAttribute("aria-valuemax")).toBe("22654");
  probe(mock, { type: "embedding", progress: { done: 120, total: 900, unit: "chunks" } });
  await waitFor(() =>
    expect(rowOf("pruefordnung.pdf").textContent).toContain(
      "Suchmodell rechnet: Abschnitt 120 von 900",
    ),
  );
  // Without an amount, the word of the stage and no bar.
  probe(mock, { type: "chunking", progress: null });
  await waitFor(() => expect(rowOf("pruefordnung.pdf").textContent).toContain("wird zerlegt"));
  expect(within(rowOf("pruefordnung.pdf")).queryByRole("progressbar")).toBeNull();
  mock.emit("ingest_finished", { op: "probe" });
  await waitFor(() => expect(rowOf("pruefordnung.pdf").textContent).toContain("Eingelesen"));
  // English numbers and text.
  i18n.language = "en";
  probe(mock, { type: "parsing", progress: { done: 1234, total: 22654, unit: "pages" } });
  await waitFor(() =>
    expect(rowOf("pruefordnung.pdf").textContent).toContain("Reading page 1,234 of 22,654"),
  );
  mock.emit("ingest_finished", { op: "probe" });
});

test("L59 the stage stays over a change of view: the library opened again still shows it", async () => {
  const mock = await fresh();
  const first = render(Library);
  await screen.findByRole("heading", { level: 2, name: "Dokumente" });
  await openGroups();
  probe(mock, { type: "parsing", progress: { done: 3, total: 10, unit: "pages" } });
  await waitFor(() =>
    expect(rowOf("pruefordnung.pdf").textContent).toContain("Liest Seite 3 von 10"),
  );
  first.unmount();
  // No event while the library is closed; the record says only „queued“.
  await ready();
  await openGroups();
  expect(rowOf("pruefordnung.pdf").textContent).toContain("Liest Seite 3 von 10");
  mock.emit("ingest_finished", { op: "probe" });
});

test("L60 a file already in progress when the interface starts shows its stage, not „Wartet“", async () => {
  const mock = await fresh({ scenarios: ["ingest-paused"] });
  // The run is under way before the shell listens again (web view loaded during a run).
  await vi.waitFor(async () => {
    const list = await mock.api.get_ingest_progress();
    expect(list.find((p) => p.event.path === HANDBOOK)?.waiting).toBe("thorough");
  });
  resetShell();
  await startStatus();
  await ready();
  await openGroups();
  await waitFor(() =>
    expect(rowOf("Handbuch Kühlzelle.pdf").textContent).toContain(
      "Wartet, bis „Gründlich“ fertig ist",
    ),
  );
  await endPausedRun(mock);
});

test("L60 a file reading when the interface starts shows its page, without any event", async () => {
  const mock = await fresh();
  // The backend keeps a file reading; no event comes after the start.
  spied(mock, {
    get_ingest_progress: async () => [
      {
        op: null,
        event: {
          path: "C:\\Ablage\\pruefordnung.pdf",
          status: { type: "parsing", progress: { done: 7, total: 10, unit: "pages" } },
          completed: 0,
          total: 1,
          size_bytes: 4_800_000,
        },
        waiting: null,
      },
    ],
  });
  resetShell();
  await startStatus();
  await ready();
  await openGroups();
  await waitFor(() =>
    expect(rowOf("pruefordnung.pdf").textContent).toContain("Liest Seite 7 von 10"),
  );
  expect(within(rowOf("pruefordnung.pdf")).getByRole("progressbar")).toBeTruthy();
  // The status bar took the run from the list too; its end clears both.
  mock.emit("ingest_finished", { op: null });
  await waitFor(() => expect(screen.queryByText(/Liest Seite/)).toBeNull());
});

test("L61 a file that waits for „Gründlich“ shows as waiting with the reason, in the row and the line", async () => {
  const mock = await fresh({ scenarios: ["ingest-paused"] });
  await ready();
  // The folder's files are `queued` in the library from an earlier session (app started
  // again); its first PDF waits and never ends.
  await waitFor(() =>
    expect(rowOf("Handbuch Kühlzelle.pdf").textContent).toContain(
      "Wartet, bis „Gründlich“ fertig ist",
    ),
  );
  expect(within(rowOf("Handbuch Kühlzelle.pdf")).queryByRole("progressbar")).toBeNull();
  const overall = screen.getByRole("progressbar", { name: "Einlesen insgesamt" });
  expect(overall.getAttribute("aria-valuetext")).toMatch(
    /^\d+ von \d+ Dateien · 0 % · wartet, bis „Gründlich“ fertig ist$/,
  );
  await endPausedRun(mock);
});

test("L62 the line of the run: files, percent by work, „Restzeit wird berechnet“, then the time", async () => {
  const mock = await fresh({ scenarios: ["ingesting"] });
  await ready();
  const overall = await screen.findByRole("progressbar", { name: "Einlesen insgesamt" });
  await waitFor(() =>
    expect(overall.getAttribute("aria-valuetext")).toMatch(
      /^\d+ von \d+ Dateien · \d+ % · Restzeit wird berechnet$/,
    ),
  );
  await mock.whenIdle();
  await waitFor(() =>
    expect(screen.queryByRole("progressbar", { name: "Einlesen insgesamt" })).toBeNull(),
  );
});

test("L62 the line's texts: with and without time left, in both languages", async () => {
  await fresh();
  const files = { completed: 3, total: 5 };
  const line = (overall: OverallProgress) => {
    const view = render(Overall, { files, overall });
    const text = view.container.querySelector("p")!.textContent;
    view.unmount();
    return text;
  };
  const at = (remainingSeconds: number | null) => ({
    percent: 38,
    remainingSeconds,
    waiting: null,
  });
  expect(line(at(null))).toBe("3 von 5 Dateien · 38 % · Restzeit wird berechnet");
  expect(line(at(7200))).toBe("3 von 5 Dateien · 38 % · noch etwa 2 h");
  expect(line(at(80 * 60))).toBe("3 von 5 Dateien · 38 % · noch etwa 1 h 20 min");
  expect(line(at(7 * 60))).toBe("3 von 5 Dateien · 38 % · noch etwa 7 min");
  expect(line(at(20))).toBe("3 von 5 Dateien · 38 % · noch weniger als 1 min");
  expect(line({ percent: null, remainingSeconds: null, waiting: null })).toBe(
    "3 von 5 Dateien · Restzeit wird berechnet",
  );
  expect(line({ percent: 38, remainingSeconds: null, waiting: "thorough" })).toBe(
    "3 von 5 Dateien · 38 % · wartet, bis „Gründlich“ fertig ist",
  );
  i18n.language = "en";
  expect(line(at(7200))).toBe("3 of 5 files · 38 % · about 2 h left");
  expect(line(at(null))).toBe("3 of 5 files · 38 % · calculating time left");
});

test("L65 without a run the line keeps its place with a calm text and no progress bar", async () => {
  await fresh();
  const rest = { percent: null, remainingSeconds: null, waiting: null };
  const line = (props: Record<string, unknown>) => {
    const view = render(Overall, { files: null, overall: rest, ...props });
    const text = view.container.querySelector("p")!.textContent;
    // Cut with „…“ when too long, the whole text stays in the title.
    expect(view.container.querySelector("p")!.title).toBe(text);
    const bars = view.container.querySelectorAll(".bar");
    expect(bars).toHaveLength(1);
    expect(bars[0].getAttribute("role")).toBeNull();
    expect(bars[0].getAttribute("aria-hidden")).toBe("true");
    view.unmount();
    return text;
  };
  expect(line({ rest: "done" })).toBe("Alles eingelesen");
  expect(line({ rest: "idle" })).toBe("Einlesen ruht");
  expect(line({ rest: "idle", failed: 1 })).toBe("Einlesen ruht · 1 Datei fehlgeschlagen");
  expect(line({ rest: "idle", failed: 1200 })).toBe("Einlesen ruht · 1.200 Dateien fehlgeschlagen");
  expect(line({ rest: "empty" })).toBe("Noch kein Ordner angemeldet");
  i18n.language = "en";
  expect(line({ rest: "done" })).toBe("Everything read in");
  expect(line({ rest: "idle", failed: 2 })).toBe("Not reading in · 2 files failed");
  expect(line({ rest: "empty" })).toBe("No folder added yet");
});

test("L65 the library shows the calm line, and the card keeps the room of its bar", async () => {
  const mock = await fresh();
  await ready();
  await waitFor(() => expect(screen.getByText("Alles eingelesen")).toBeTruthy());
  expect(screen.queryByRole("progressbar")).toBeNull();
  expect(card("C:\\Ablage").querySelector(".bar[aria-hidden='true']")).not.toBeNull();
  await mock.api.remove_folder({ path: "C:\\Ablage" });
  await waitFor(() => expect(screen.getByText("Noch kein Ordner angemeldet")).toBeTruthy());
  expect(screen.getByRole("heading", { level: 2, name: "Noch keine Dokumente" })).toBeTruthy();
});

test("L63 a file of a folder just registered shows its stage before it is done", async () => {
  const mock = await fresh({ tickMs: 40 });
  // Without the fixture folder: no other file of the run ends first and reloads the list.
  await mock.api.remove_folder({ path: "C:\\Ablage" });
  await mock.whenIdle();
  render(Library);
  await screen.findByRole("button", { name: "Ordner anmelden" });
  const terminal: string[] = [];
  const stop = await backend.listen("ingest_progress", ({ event }) => {
    if (["indexed", "failed", "unchanged"].includes(event.status.type)) terminal.push(event.path);
  });
  await fireEvent.click(screen.getByRole("button", { name: "Ordner anmelden" }));
  // Its record is `queued` from the start of its processing; the list notices the file in
  // progress and loads it, without waiting for a finished file.
  await waitFor(
    () => {
      expect(rowOf("Handbuch Kühlzelle.pdf").textContent).toMatch(
        /Liest Seite \d+ von 120|wird gelesen/,
      );
      expect(terminal).toEqual([]);
    },
    { interval: 5 },
  );
  stop();
  await mock.whenIdle();
});

/** Ends the run of `ingest-paused`, whose file waits until it is cancelled. */
async function endPausedRun(mock: Awaited<ReturnType<typeof fresh>>) {
  await mock.api.remove_folder({ path: PROJECTS });
  await mock.whenIdle();
}
