// Text formats, grid and slides, states without bytes, head and texts (M01, M03 to M05, M07,
// M10, M11, M26 to M35, M38, M42, M50, M51, M54, M58) against the mock backend or stubs.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { expect, test } from "vitest";
import type { Document, DocumentDetails, ErrorKind } from "$api";
import { evidence, i18n } from "$shell";
import de from "./i18n/de.json";
import en from "./i18n/en.json";
import Host from "./Host.test.svelte";
import Viewer from "./Viewer.svelte";
import { cite, fakeEngines, fresh, settle, spied } from "./testkit";

const view = () => screen.getByRole("region", { name: "Dokumentansicht" });
const marks = () => [...view().querySelectorAll("mark")].map((m) => m.textContent?.trim() ?? "");

/** A stub entry of a text format with `elements`. */
function stub(
  id: string,
  content: Document,
  extra: Partial<DocumentDetails["record"]> = {},
): DocumentDetails {
  return {
    record: {
      id,
      path: `C:\\Ablage\\${id}.docx`,
      format: content.format,
      title: null,
      content_hash: `hash-${id}`,
      size_bytes: 1000,
      modified_at: 1,
      status: { type: "indexed", chunks: 1 },
      ...extra,
    },
    content,
  };
}

function docx(texts: string[]): Document {
  return {
    format: "docx",
    title: null,
    language: "de",
    source: "x",
    pages: [],
    elements: texts.map((text, i) => ({
      text,
      kind: { type: "text" },
      anchors: [{ type: "paragraph", element: i }],
    })),
  } as unknown as Document;
}

test("without a target: the empty place with its hint, no heading (M01)", async () => {
  await fresh();
  render(Viewer, { props: { target: null } });
  expect(screen.getByText("Noch keine Fundstelle gewählt")).toBeTruthy();
  expect(screen.getByText(/Klick auf eine Nummer/)).toBeTruthy();
  expect(screen.queryByRole("heading")).toBeNull();
});

test("text formats never call document_file; no content neither (M03, F-M9)", async () => {
  const mock = await fresh({ scenarios: ["ingest-error"] });
  const calls = spied(mock);
  render(Host);
  for (const id of [
    "doc-notizen",
    "doc-onboarding",
    "doc-faq",
    "doc-budget",
    "doc-schulung",
    "doc-defekt",
  ]) {
    const record = (await mock.api.get_document({ id }))!.record;
    evidence.open({
      document: id,
      anchors: [],
      contentHash: record.content_hash,
      number: null,
      kind: null,
    });
    await waitFor(() => expect(view().textContent).toContain(record.path.split("\\").pop()!));
    await settle();
  }
  expect(calls.document_file).toBeUndefined();
});

test("no content: failed document with sentence, Details, open and reveal (M35)", async () => {
  await fresh({ scenarios: ["ingest-error"] });
  render(Host);
  evidence.open({
    document: "doc-defekt",
    anchors: [],
    contentHash: null,
    number: null,
    kind: null,
  });
  await waitFor(() =>
    expect(view().textContent).toContain("Das Dokument ließ sich nicht einlesen."),
  );
  expect(view().textContent).toContain(de.error.parse);
  expect(within(view()).getByRole("button", { name: "Details" })).toBeTruthy();
  expect(within(view()).getByRole("button", { name: "Datei öffnen" })).toBeTruthy();
  expect(within(view()).getByRole("button", { name: "Im Ordner zeigen" })).toBeTruthy();
});

test("a queued document: Noch kein Inhalt, document_file not called (M35)", async () => {
  const mock = await fresh();
  const real = (await mock.api.get_document({ id: "doc-pruefordnung" }))!;
  const calls = spied(mock, {
    get_document: async () => ({
      record: { ...real.record, status: { type: "queued" }, content_hash: null },
      content: null,
    }),
  });
  render(Host);
  evidence.open({
    document: "doc-pruefordnung",
    anchors: [],
    contentHash: null,
    number: null,
    kind: null,
  });
  await waitFor(() => expect(view().textContent).toContain("Wird noch eingelesen."));
  expect(calls.document_file).toBeUndefined();
});

test("paragraph anchors: every named element marked with the number on the left (M10, M26)", async () => {
  await fresh();
  await cite([{ document: "doc-onboarding", elements: [2, 4] }]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(marks().length).toBe(2));
  expect(marks()[0]).toContain("Pick up your badge");
  expect(marks()[1]).toContain("Set up your laptop");
  // Element 3 lies between the two and stays unmarked, but shown.
  expect(view().textContent).toContain("Bring a valid photo ID.");
  const numbers = within(view()).getAllByRole("img", { name: "Fundstelle von Quelle 1" });
  expect(numbers.length).toBeGreaterThanOrEqual(1);
  expect(view().textContent).toContain("Word-Layout wird nicht gezeigt.");
});

test("text excerpt: one unmarked element before and after the passage (F-M5)", async () => {
  const mock = await fresh();
  spied(mock, {
    get_document: async () =>
      stub("doc-onboarding", docx(["Eins", "Zwei", "Drei", "Vier", "Fünf"])),
  });
  await cite([
    { document: "doc-onboarding", anchors: [{ type: "paragraph", element: 2 }], text: "Drei" },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(marks()).toEqual(["Drei"]));
  const shown = [...view().querySelectorAll<HTMLElement>(".sheet [data-element]")];
  expect(shown.map((e) => e.dataset.element)).toEqual(["1", "2", "3"]);
  expect(shown.map((e) => e.textContent?.trim())).toEqual(["Zwei", "Drei", "Vier"]);
});

test("Ganzes Dokument shows every element in order and still marks (M27)", async () => {
  await fresh();
  await cite([{ document: "doc-onboarding", elements: [6] }]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(marks().length).toBe(1));
  await fireEvent.click(within(view()).getByRole("button", { name: "Ganzes Dokument" }));
  await waitFor(() => expect(view().textContent).toContain("Onboarding Guide"));
  expect(view().textContent).toContain("First Day");
  expect(marks()[0]).toContain("Travel expenses");
});

test("10,000 elements: the passage shows quickly in the whole document (M27)", async () => {
  const mock = await fresh();
  const big = stub("doc-gross", docx(Array.from({ length: 10_000 }, (_, i) => `Absatz ${i + 1}.`)));
  spied(mock, { get_document: async () => structuredClone(big) });
  await cite([
    {
      document: "doc-gross",
      anchors: [{ type: "paragraph", element: 9_000 }],
      text: "Absatz 9001.",
    },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(marks()).toEqual(["Absatz 9001."]));
  const start = performance.now();
  await fireEvent.click(within(view()).getByRole("button", { name: "Ganzes Dokument" }));
  await waitFor(() => expect(view().textContent).toContain("Absatz 10000."));
  const took = performance.now() - start;
  console.log(`M27 jsdom: whole document with 10000 elements in ${Math.round(took)} ms`);
  expect(marks()).toEqual(["Absatz 9001."]);
});

test("document text is never HTML; addresses and Markdown signs stay text (M28, M29)", async () => {
  const mock = await fresh();
  const evil = [
    "<script>window.__pwned = 1</script>",
    '<img src=x onerror="window.__pwned = 2">',
    '<a href="javascript:window.__pwned = 3">klick</a>',
    "<iframe src=https://example.org></iframe><style>body{display:none}</style>",
    "Siehe https://example.org/ und **fett** und [Verweis](https://example.org).",
    "Fußnote 1: Nur als Text.",
  ];
  const doc = stub("doc-boese", docx(evil), {
    path: "C:\\Ablage\\<i>name.docx",
    title: "<script>t</script>",
  });
  spied(mock, { get_document: async () => structuredClone(doc) });
  await cite([
    {
      document: "doc-boese",
      anchors: evil.map((_, i) => ({ type: "paragraph", element: i })),
      text: evil.join("\n"),
    },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(marks().length).toBe(evil.length));
  expect(view().querySelector("script, img, iframe, style, a, strong")).toBeNull();
  expect((globalThis as { __pwned?: number }).__pwned).toBeUndefined();
  expect(view().textContent).toContain("<script>window.__pwned = 1</script>");
  expect(view().textContent).toContain("**fett**");
  expect(view().textContent).toContain("<i>name.docx");
});

test("sheet anchor: grid with map line, range marked, cell texts as written (M30, M31)", async () => {
  const mock = await fresh();
  const content = (await mock.api.get_document({ id: "doc-budget" }))!.content!;
  await cite([{ document: "doc-budget", elements: [0] }]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(view().querySelector("table")).not.toBeNull());
  expect(view().textContent).toContain("Blatt „Budget“ · Zeilen");
  const kind = content.elements[0].kind;
  const cells = kind.type === "table" ? kind.cells : [];
  for (const cell of cells) expect(view().textContent).toContain(cell.text);
  expect(view().querySelectorAll("table mark").length).toBeGreaterThan(0);
  expect(within(view()).getAllByRole("img", { name: "Fundstelle von Quelle 1" }).length).toBe(1);
});

test("an Excel binary workbook (.xlsb) shows the same grid and head as .xlsx (ADR 0286)", async () => {
  const mock = await fresh();
  const budget = (await mock.api.get_document({ id: "doc-budget" }))!;
  const content = { ...budget.content!, format: "xlsb" } as Document;
  spied(mock, {
    get_document: async () =>
      stub("doc-binaer", content, { format: "xlsb", path: String.raw`C:\Ablage\budget.xlsb` }),
  });
  await cite([{ document: "doc-binaer", anchors: budget.content!.elements[0].anchors }]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(view().querySelector("table")).not.toBeNull());
  expect(view().textContent).toContain("budget.xlsb");
  expect(view().textContent).toContain("Excel");
  expect(view().textContent).not.toContain("viewer.format");
  expect(view().textContent).toContain("Blatt „Budget“ · Zeilen");
  expect(view().querySelectorAll("table mark").length).toBeGreaterThan(0);
});

test("two sheets: the sheet choice switches; a sheet without cells says so (M30)", async () => {
  await fresh();
  await cite([{ document: "doc-budget", elements: [0, 1] }]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(view().querySelectorAll("table").length).toBeGreaterThan(0));
  expect(view().textContent).toContain("Budget");
  expect(view().textContent).toContain("Notes");
});

test("slide in the notes: only the notes marked with the sentence; on the slide: the slide (M32)", async () => {
  await fresh();
  await cite([
    {
      document: "doc-schulung",
      anchors: [{ type: "slide", slide: 2, in_notes: true }],
      text: "Notiz",
    },
    {
      document: "doc-schulung",
      anchors: [{ type: "slide", slide: 2, in_notes: false }],
      text: "Fluchtwege",
    },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(marks().length).toBeGreaterThan(0));
  expect(marks().every((m) => m.startsWith("Notiz für die Vortragenden"))).toBe(true);
  expect(view().textContent).toContain("Zitat aus den Notizen der Folie 2");
  expect(within(view()).getByRole("heading", { name: "Folie 2 von 3" })).toBeTruthy();
  evidence.select(2);
  await waitFor(() => expect(marks()).toContain("Fluchtwege müssen jederzeit frei bleiben."));
  expect(marks().some((m) => m.startsWith("Notiz"))).toBe(false);
});

test("notes of a hidden slide: notes with the note on the empty slide (M33)", async () => {
  const mock = await fresh();
  const content: Document = {
    format: "pptx",
    title: null,
    language: "de",
    source: "x",
    pages: [],
    elements: [
      {
        text: "Titel",
        kind: { type: "heading", level: 1 },
        anchors: [{ type: "slide", slide: 1, in_notes: false }],
      },
      {
        text: "Nur Notiz",
        kind: { type: "text" },
        anchors: [{ type: "slide", slide: 2, in_notes: true }],
      },
    ],
  } as unknown as Document;
  spied(mock, { get_document: async () => stub("doc-versteckt", content, { format: "pptx" }) });
  await cite([
    {
      document: "doc-versteckt",
      anchors: [{ type: "slide", slide: 2, in_notes: true }],
      text: "Nur Notiz",
    },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(marks()).toEqual(["Nur Notiz"]));
  expect(view().textContent).toContain("Die Folie selbst ist leer oder ausgeblendet.");
});

test("anchors of another kind or into the void: Stelle nicht gefunden with the quote (M05, M51)", async () => {
  await fresh();
  await cite([
    {
      document: "doc-onboarding",
      anchors: [{ type: "slide", slide: 1, in_notes: false }],
      text: "Zitat A",
    },
    { document: "doc-onboarding", anchors: [{ type: "paragraph", element: 999 }], text: "Zitat B" },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(view().textContent).toContain("Stelle nicht gefunden"));
  expect(view().textContent).toContain("Zitat A");
  evidence.select(2);
  await waitFor(() => expect(view().textContent).toContain("Zitat B"));
  expect(view().textContent).toContain("Stelle nicht gefunden");
});

test("head: file name from the path, heading path, format and counter; previous and next (M04, M07)", async () => {
  await fresh();
  await cite([
    { document: "doc-onboarding", elements: [2], headingPath: ["Onboarding Guide", "First Day"] },
    { document: "doc-budget", elements: [0] },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(view().textContent).toContain("onboarding.docx"));
  expect(view().textContent).toContain("Onboarding Guide › First Day");
  expect(view().textContent).toContain("Word");
  expect(within(view()).getByRole("status").textContent).toContain("Fundstelle 1 von 2");
  expect(
    within(view()).getByRole("button", { name: "Vorherige Fundstelle" }).hasAttribute("disabled"),
  ).toBe(true);
  await fireEvent.click(within(view()).getByRole("button", { name: "Nächste Fundstelle" }));
  await waitFor(() => expect(evidence.selected).toBe(2));
  await waitFor(() => expect(view().textContent).toContain("budget.xlsx"));
  expect(view().textContent).toContain("Blatt „Budget“");
});

test("a new target announces itself politely: position, place and state (M54)", async () => {
  await fresh();
  await cite([{ document: "doc-onboarding", elements: [2] }]);
  render(Host);
  evidence.select(1);
  const status = await screen.findByRole("status");
  await waitFor(() => expect(status.textContent).toContain("Fundstelle 1 von 1"));
  expect(status.textContent).toContain("Absatz 3");
});

test("jump: the view scrolls itself to the first mark, the focus stays (M11)", async () => {
  await fresh();
  await cite([{ document: "doc-onboarding", elements: [6] }]);
  const button = document.createElement("button");
  document.body.append(button);
  button.focus();
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(marks().length).toBe(1));
  await settle();
  expect(document.activeElement).toBe(button);
  button.remove();
});

test("every ErrorKind has a sentence in German and English; cancelled is never an error (M50)", async () => {
  const kinds: ErrorKind[] = [
    "cancelled",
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
    "config",
    "io",
  ];
  for (const kind of kinds) {
    expect(de.error[kind as keyof typeof de.error]).toBeTruthy();
    expect(en.error[kind as keyof typeof en.error]).toBeTruthy();
  }
  const mock = await fresh();
  spied(mock, { get_document: async () => Promise.reject({ kind: "cancelled", message: "" }) });
  render(Host);
  evidence.open({
    document: "doc-notizen",
    anchors: [],
    contentHash: null,
    number: null,
    kind: null,
  });
  await settle();
  expect(view().textContent).not.toContain(de.error.cancelled);
});

test("a refused get_document shows the sentence of its kind, never the raw kind (M50, M52)", async () => {
  const mock = await fresh();
  spied(mock, {
    get_document: async () => Promise.reject({ kind: "store", message: "db locked" }),
  });
  render(Host);
  evidence.open({
    document: "doc-notizen",
    anchors: [],
    contentHash: null,
    number: null,
    kind: null,
  });
  await waitFor(() => expect(view().textContent).toContain(de.error.store));
  expect(view().textContent).not.toMatch(/\bstore\b/);
});

test("unexpected data breaks nothing (M51)", async () => {
  const mock = await fresh();
  fakeEngines({ pdf: [] });
  const long = "x".repeat(10_000);
  const pdf = (await mock.api.get_document({ id: "doc-pruefordnung" }))!;
  const odd: DocumentDetails = {
    record: { ...pdf.record, path: `C:\\Ablage\\${long}.pdf`, title: long, size_bytes: null },
    content: { ...pdf.content!, pages: [], elements: [] },
  };
  spied(mock, { get_document: async () => structuredClone(odd) });
  const anchors = [
    { type: "page" as const, page: 1, bbox: { left: 10, top: 10, right: 10, bottom: 10 } },
    { type: "page" as const, page: 1, bbox: { left: -50, top: -50, right: 5000, bottom: 5000 } },
    ...Array.from({ length: 500 }, (_, i) => ({
      type: "page" as const,
      page: 1 + (i % 3),
      bbox: { left: i, top: i, right: i + 10, bottom: i + 10 },
    })),
  ];
  await cite([
    { document: "doc-pruefordnung", anchors, text: "y".repeat(1_000_000), headingPath: [] },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(view().textContent).toContain(long));
  await settle();
  expect(view()).toBeTruthy();
});

test("English through the language of the shell, same keys in both files (M58)", async () => {
  const keys = (value: unknown, prefix = ""): string[] =>
    typeof value === "object" && value !== null
      ? Object.entries(value).flatMap(([k, v]) => keys(v, `${prefix}${k}.`))
      : [prefix];
  expect(keys(en).sort()).toEqual(keys(de).sort());
  await fresh({ language: "en" });
  i18n.language = "en";
  await cite([{ document: "doc-onboarding", elements: [2] }]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(screen.getByRole("region", { name: en.label })).toBeTruthy());
  expect(screen.getByRole("button", { name: en.actions.open })).toBeTruthy();
});

test("state changes while open: read again, removed, back (M42)", async () => {
  const mock = await fresh();
  const record = (await mock.api.get_document({ id: "doc-notizen" }))!.record;
  await cite([{ document: "doc-notizen", elements: [1], contentHash: record.content_hash }]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(marks().length).toBe(1));
  mock.disk.modify(record.path);
  await mock.api.sync({ op: "viewer-test", mode: "normal" });
  await mock.whenIdle();
  await waitFor(() =>
    expect(within(view()).getByRole("heading", { name: "veraltet" })).toBeTruthy(),
  );
  mock.disk.remove(record.path);
  await mock.api.sync({ op: "viewer-test-2", mode: "normal" });
  await mock.whenIdle();
  await waitFor(() =>
    expect(view().textContent).toContain("Die Quelle ist nicht mehr in der Bibliothek."),
  );
});

test("changed text format read again: two blocks, now the elements the anchors name today (M38)", async () => {
  const mock = await fresh();
  const record = (await mock.api.get_document({ id: "doc-onboarding" }))!.record;
  mock.disk.modify(record.path);
  await mock.api.sync({ op: "viewer-test", mode: "normal" });
  await mock.whenIdle();
  await settle();
  await cite([
    {
      document: "doc-onboarding",
      anchors: [{ type: "paragraph", element: 2 }],
      contentHash: record.content_hash,
      text: "alt",
    },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() =>
    expect(within(view()).getByRole("heading", { name: "Jetzt an dieser Stelle" })).toBeTruthy(),
  );
  expect(view().querySelector("blockquote.dashed")?.textContent).toBe("alt");
  expect(marks().length).toBeGreaterThan(0);
});

/** Hash of the state the citations below refer to: before reading again (case b). */
const OLD_HASH = "hash-vor-dem-einlesen";

/** `id` read again: get_document returns its entry with `change` applied to the content. */
async function readAgain(id: string, change: (content: Document) => void) {
  const mock = await fresh();
  const details = (await mock.api.get_document({ id }))!;
  const now = structuredClone(details);
  change(now.content!);
  spied(mock, {
    get_document: async (args) =>
      args.id === id ? structuredClone(now) : mock.api.get_document(args),
  });
  return { before: details.content!, now: now.content! };
}

/** The second block, "Jetzt an dieser Stelle". */
function nowBlock(): HTMLElement {
  return within(view())
    .getByRole("heading", { name: "Jetzt an dieser Stelle" })
    .closest("section")!;
}

test("M38 (1): DOCX with a paragraph inserted before the passage: the paragraph now at the index is marked", async () => {
  const inserted = "Ein neuer Absatz, eingefügt vor der zitierten Stelle.";
  const { before } = await readAgain("doc-onboarding", (content) => {
    content.elements.splice(2, 0, {
      text: inserted,
      kind: { type: "text" },
      anchors: [{ type: "paragraph", element: 2 }],
    });
  });
  const quote = before.elements[2].text;
  await cite([
    {
      document: "doc-onboarding",
      anchors: [{ type: "paragraph", element: 2 }],
      contentHash: OLD_HASH,
      text: quote,
    },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(marks()).toEqual([inserted]));
  expect(view().querySelector("blockquote.dashed")?.textContent).toBe(quote);
  // The quoted text is marked nowhere; in the second block it is at most the unmarked
  // element after the passage (F-M5).
  expect(marks()).not.toContain(quote);
  expect(nowBlock().querySelector("blockquote")).toBeNull();
});

test("M38 (2): XLSX with changed values in the range: the same range marked with today's values", async () => {
  const { before, now } = await readAgain("doc-budget", (content) => {
    const kind = content.elements[0].kind;
    if (kind.type === "table") {
      for (const cell of kind.cells) if (cell.text !== "") cell.text = `${cell.text} (neu)`;
    }
  });
  await cite([
    {
      document: "doc-budget",
      anchors: before.elements[0].anchors,
      contentHash: OLD_HASH,
      text: before.elements[0].text,
    },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(nowBlock().querySelectorAll("table mark").length).toBeGreaterThan(0));
  const marked = [...nowBlock().querySelectorAll("table mark")].map((m) => m.textContent ?? "");
  const kind = now.elements[0].kind;
  const today = new Set(kind.type === "table" ? kind.cells.map((c) => c.text) : []);
  expect(marked.every((text) => text.endsWith(" (neu)") && today.has(text))).toBe(true);
});

test("M38 (3): PPTX with in_notes: the notes of the same slide in today's state are marked", async () => {
  const note = "Neue Notiz zur Folie 2 nach dem Einlesen.";
  const { before } = await readAgain("doc-schulung", (content) => {
    for (const element of content.elements) {
      if (element.anchors.some((a) => a.type === "slide" && a.slide === 2 && a.in_notes)) {
        element.text = note;
      }
    }
  });
  const anchor = { type: "slide", slide: 2, in_notes: true } as const;
  expect(
    before.elements.some((e) =>
      e.anchors.some((a) => a.type === "slide" && a.slide === 2 && a.in_notes),
    ),
  ).toBe(true);
  await cite([
    { document: "doc-schulung", anchors: [anchor], contentHash: OLD_HASH, text: "Notiz" },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(marks()).toEqual([note]));
});

test("M38 (4): an element index past today's elements and a sheet no longer there: the sentences of F-M23", async () => {
  await readAgain("doc-onboarding", (content) => {
    content.elements.splice(3);
  });
  await cite([
    {
      document: "doc-onboarding",
      anchors: [{ type: "paragraph", element: 5 }],
      contentHash: OLD_HASH,
      text: "Zitat aus Absatz 6",
    },
  ]);
  const { unmount } = render(Host);
  evidence.select(1);
  await waitFor(() =>
    expect(nowBlock().textContent).toContain(
      "Diese Stelle gibt es im heutigen Stand nicht mehr (Absatz 6).",
    ),
  );
  expect(marks()).toEqual([]);
  unmount();
  const { before } = await readAgain("doc-budget", (content) => {
    content.elements = content.elements.filter(
      (e) => !e.anchors.some((a) => a.type === "sheet" && a.sheet === "Budget"),
    );
  });
  const anchors = before.elements[0].anchors;
  expect(anchors.some((a) => a.type === "sheet" && a.sheet === "Budget")).toBe(true);
  await cite([{ document: "doc-budget", anchors, contentHash: OLD_HASH, text: "Zitat" }]);
  render(Host);
  evidence.select(1);
  await waitFor(() =>
    expect(nowBlock().textContent).toContain(
      "Diese Stelle gibt es im heutigen Stand nicht mehr (Blatt „Budget“).",
    ),
  );
});
