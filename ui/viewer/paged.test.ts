// PDF and image in the view with stand-in engines (M03, M10 to M12, M14, M19 to M21, M24,
// M34 to M37, M39 to M41, M45, M46, M49, M52): jsdom draws nothing, so the stand-ins report
// sizes and count opening, drawing and releasing.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { beforeEach, expect, test } from "vitest";
import type { ApiError, Document, DocumentDetails, MockBackend } from "$api";
import { evidence, libraryStatus } from "$shell";
import Host from "./Host.test.svelte";
import { cite, fakeEngines, fresh, layout, settle, spied } from "./testkit";

const PDF = "doc-pruefordnung";
const SCAN = "doc-wartung-scan";

beforeEach(() => layout());

const view = () => screen.getByRole("region", { name: "Dokumentansicht" });

test("PDF passage: page map, excerpt with mark and number, the bytes once (M03, M10, M12)", async () => {
  const mock = await fresh();
  const log = fakeEngines();
  const calls = spied(mock);
  await cite([
    { document: PDF, elements: [2] },
    { document: PDF, elements: [4] },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(view().querySelector("figure.excerpt canvas")).not.toBeNull());
  expect(within(view()).getByRole("navigation", { name: "Lageplan" })).toBeTruthy();
  const mark = view().querySelector("figure.excerpt mark.area")!;
  expect(mark.classList.contains("found")).toBe(false);
  const number = within(view()).getAllByRole("img", { name: "Fundstelle von Quelle 1" });
  expect(number.length).toBeGreaterThan(0);
  expect(number[0].textContent).toBe("1");
  // Another passage of the same document loads nothing again (F-M14).
  evidence.select(2);
  await waitFor(() => expect(view().textContent).toContain("Fundstelle 2 von 2"));
  await settle();
  expect(calls.document_file).toHaveLength(1);
  expect(calls.get_document?.length).toBe(1 + 2);
  expect(log.opened).toBe(1);
  expect(calls.document_file![0]).toEqual({ id: PDF });
});

test("+ and − step by 25 % up to 300 %, Mehr Umgebung grows the excerpt (M12, F-M2)", async () => {
  await fresh();
  const log = fakeEngines();
  await cite([{ document: PDF, elements: [2] }]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(log.draws.length).toBeGreaterThan(0));
  const bigger = within(view()).getByRole("button", { name: "Vergrößern" });
  const smaller = within(view()).getByRole("button", { name: "Verkleinern" });
  const percent = () => view().querySelector(".zoom .percent")?.textContent ?? "";
  expect(percent()).toBe("eingepasst");
  await fireEvent.click(bigger);
  await waitFor(() => expect(percent()).toMatch(/^\d+ %$/));
  for (let i = 0; i < 20; i++) await fireEvent.click(bigger);
  await waitFor(() => expect(percent()).toBe("300 %"));
  expect((bigger as HTMLButtonElement).disabled).toBe(true);
  await fireEvent.click(smaller);
  await waitFor(() => expect(percent()).toBe("275 %"));
  const paper = () => view().querySelector<HTMLElement>("figure.excerpt [data-clip]")!;
  const before = paper().dataset.clip;
  await fireEvent.click(within(view()).getByRole("button", { name: "Mehr Umgebung" }));
  await waitFor(() => expect(paper().dataset.clip).not.toBe(before));
});

test("at most six excerpts open, the rest behind Weitere Teile (F-M2)", async () => {
  await fresh();
  fakeEngines({ pdf: Array.from({ length: 8 }, () => ({ width: 595, height: 842 })) });
  const anchors = Array.from({ length: 8 }, (_, i) => ({
    type: "page" as const,
    page: i + 1,
    bbox: { left: 72, top: 100, right: 400, bottom: 130 },
  }));
  await cite([{ document: PDF, anchors, text: "Acht Teile" }]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(view().querySelectorAll("figure.excerpt")).toHaveLength(6));
  const more = within(view()).getByRole("button", { name: "Weitere Teile (2)" });
  await fireEvent.click(more);
  await waitFor(() => expect(view().querySelectorAll("figure.excerpt")).toHaveLength(8));
});

test("the page map stands beside the excerpts from 440 px, above them below (F-M3)", async () => {
  for (const [width, side] of [
    [439, false],
    [440, true],
  ] as const) {
    layout(width);
    await fresh();
    fakeEngines();
    await cite([{ document: PDF, elements: [2] }]);
    const { unmount } = render(Host);
    evidence.select(1);
    await waitFor(() => expect(view().querySelector("figure.excerpt canvas")).not.toBeNull());
    await settle();
    expect(view().querySelector(".paged")!.classList.contains("side"), `${width}`).toBe(side);
    unmount();
  }
});

test("Ganze Seite and back to the excerpt (M12, M15)", async () => {
  await fresh();
  fakeEngines();
  await cite([{ document: PDF, elements: [2] }]);
  render(Host);
  evidence.select(1);
  await waitFor(() => within(view()).getByRole("button", { name: "Ganze Seite" }));
  await fireEvent.click(within(view()).getByRole("button", { name: "Ganze Seite" }));
  await waitFor(() => expect(view().querySelector("[data-whole-page='1']")).not.toBeNull());
  expect(within(view()).getByRole("region", { name: "Seiten des Dokuments" })).toBeTruthy();
  expect(within(view()).getByRole("button", { name: "Zur Stelle" })).toBeTruthy();
  const field = within(view()).getByRole("textbox");
  await fireEvent.input(field, { target: { value: "99" } });
  await fireEvent.keyDown(field, { key: "Enter" });
  await waitFor(() =>
    expect(view().textContent).toContain(
      "Seite „99“ gibt es nicht. Gib eine Zahl von 1 bis 3 ein.",
    ),
  );
  await fireEvent.click(within(view()).getByRole("button", { name: "Ausschnitt" }));
  await waitFor(() => expect(view().querySelector("figure.excerpt")).not.toBeNull());
});

test("found, not cited: dashed mark of class found, head says ungeprüft (M20)", async () => {
  await fresh();
  fakeEngines();
  await cite([{ document: PDF, elements: [2], kind: "found" }]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(view().querySelector("mark.area.found")).not.toBeNull());
  expect(view().textContent).toContain("ungeprüft");
  expect(view().querySelector(".number.found")).not.toBeNull();
});

test("opened from the library: no mark, no number, no counter, no outdated note (M34, F-M8)", async () => {
  const mock = await fresh();
  fakeEngines();
  const record = (await mock.api.get_document({ id: PDF }))!.record;
  render(Host);
  evidence.open({
    document: PDF,
    anchors: [],
    contentHash: record.content_hash,
    number: null,
    kind: null,
  });
  await waitFor(() => expect(view().querySelector("[data-whole-page]")).not.toBeNull());
  expect(view().querySelector("mark")).toBeNull();
  expect(within(view()).queryAllByRole("img", { name: /Fundstelle von Quelle/ })).toHaveLength(0);
  expect(view().textContent).not.toContain("Fundstelle 1");
  expect(view().textContent).not.toContain("veraltet");
});

test("a page that fails to draw shows a sentence and its reading version (M19)", async () => {
  await fresh();
  fakeEngines({ failDraw: [1] });
  await cite([{ document: PDF, elements: [2] }]);
  render(Host);
  evidence.select(1);
  await waitFor(() =>
    expect(view().textContent).toContain(
      "Diese Seite lässt sich nicht zeigen. Du siehst ihren eingelesenen Text.",
    ),
  );
  expect(view().querySelector("mark")).not.toBeNull();
});

test("bytes that cannot be opened: sentence, reading version with mark, never a password (M19, F-M9)", async () => {
  await fresh();
  fakeEngines({ failOpen: new Error("Invalid PDF structure") });
  await cite([{ document: PDF, elements: [2] }]);
  render(Host);
  evidence.select(1);
  await waitFor(() =>
    expect(view().textContent).toContain(
      "Die Datei lässt sich nicht zeigen. Du siehst den eingelesenen Text.",
    ),
  );
  expect(view().querySelector("mark")).not.toBeNull();
  expect(view().querySelector("input[type=password]")).toBeNull();
  const locked = within(view()).getByRole("button", { name: "Ganze Seite" });
  expect(locked.getAttribute("aria-disabled")).toBe("true");
});

test("unknown image bytes: the format sentence and the reading version (M19, M22)", async () => {
  await fresh();
  const error = new Error("no PNG, JPEG or TIFF");
  error.name = "UnknownImageError";
  fakeEngines({ failOpen: error });
  await cite([{ document: SCAN, elements: [0] }]);
  render(Host);
  evidence.select(1);
  await waitFor(() =>
    expect(view().textContent).toContain(
      "Das Bildformat wird nicht erkannt. Du siehst den eingelesenen Text.",
    ),
  );
});

test("scan: the image with mark and the note on text recognition (M21, M24)", async () => {
  await fresh();
  const log = fakeEngines();
  await cite([{ document: SCAN, elements: [0] }]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(log.draws.some((d) => d.kind === "image")).toBe(true));
  expect(view().textContent).toContain("Text aus Texterkennung. Prüf die Stelle am Bild.");
  expect(view().querySelector("figure.excerpt mark.area")).not.toBeNull();
});

test("limits of F-M24: document_file up to 200 MB (PDF) and 100 MB (image), not above (M45)", async () => {
  for (const [format, size, called] of [
    ["pdf", 200_000_000, true],
    ["pdf", 200_000_001, false],
    ["image", 100_000_000, true],
    ["image", 100_000_001, false],
    ["pdf", null, true],
  ] as const) {
    const mock = await fresh();
    fakeEngines();
    const id = format === "pdf" ? PDF : SCAN;
    const real = (await mock.api.get_document({ id }))!;
    const calls = spied(mock, {
      get_document: async () => ({ ...real, record: { ...real.record, size_bytes: size } }),
    });
    await cite([{ document: id, elements: [0] }]);
    const { unmount } = render(Host);
    evidence.select(1);
    if (called) {
      await waitFor(() => expect(calls.document_file).toHaveLength(1));
    } else {
      await waitFor(() =>
        expect(view().textContent).toContain(
          `Die Datei ist zu groß für die Ansicht (${Math.round(size! / 1_000_000)} MB).`,
        ),
      );
      expect(calls.document_file).toBeUndefined();
      expect(
        within(view()).getAllByRole("button", { name: "Datei öffnen" }).length,
      ).toBeGreaterThan(0);
    }
    unmount();
  }
});

test("an image page over 200 megapixels says so; the others show (M45)", async () => {
  const mock = await fresh();
  const log = fakeEngines();
  const real = (await mock.api.get_document({ id: SCAN }))!;
  const content = real.content!;
  const pages = [
    { ...content.pages[0], width: 20_000, height: 10_001 },
    { ...content.pages[0], page: 2 },
  ];
  spied(mock, {
    get_document: async () => ({ ...real, content: { ...content, pages } }),
  });
  await cite([
    {
      document: SCAN,
      anchors: [{ type: "page", page: 2, bbox: { left: 10, top: 10, right: 200, bottom: 60 } }],
    },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(log.draws.some((d) => d.page === 2)).toBe(true));
  await fireEvent.click(within(view()).getByRole("button", { name: "Ganze Seite" }));
  await waitFor(() =>
    expect(view().querySelector("[data-whole-page='1']")?.textContent).toContain(
      "Diese Seite lässt sich nicht zeigen",
    ),
  );
  expect(log.draws.some((d) => d.page === 1)).toBe(false);
});

test("50 switches between two PDFs and an image: at most one source open (M46)", async () => {
  const mock = await fresh();
  const log = fakeEngines();
  const other = (await mock.api.get_document({ id: PDF }))!;
  const second: DocumentDetails = {
    ...other,
    record: { ...other.record, id: "doc-zweites-pdf", path: "C:\\Ablage\\zweites.pdf" },
  };
  spied(mock, {
    get_document: async ({ id }) =>
      id === second.record.id ? structuredClone(second) : mock.api.get_document({ id }),
    document_file: async ({ id }) =>
      mock.api.document_file({ id: id === second.record.id ? PDF : id }),
  });
  await cite([
    { document: PDF, anchors: other.content!.elements[2].anchors },
    {
      document: second.record.id,
      anchors: other.content!.elements[2].anchors,
      contentHash: other.record.content_hash,
    },
    { document: SCAN, elements: [0] },
  ]);
  render(Host);
  for (let i = 0; i < 50; i++) {
    evidence.select((i % 3) + 1);
    await settle(2);
  }
  await settle();
  expect(log.opened - log.released).toBeLessThanOrEqual(1);
});

test("a source that opens after the target changed is released at once (M46, F-M14)", async () => {
  await fresh();
  let open: () => void = () => {};
  const log = fakeEngines({ gate: new Promise<void>((done) => (open = done)) });
  await cite([
    { document: PDF, elements: [2] },
    { document: "doc-notizen", elements: [1] },
  ]);
  render(Host);
  evidence.select(1);
  await settle();
  evidence.select(2);
  await waitFor(() => expect(view().textContent).toContain("notizen.md"));
  open();
  await settle();
  expect(log.opened).toBe(1);
  expect(log.released).toBe(1);
});

test("an older answer that arrives last changes nothing (M46, F-M14)", async () => {
  const mock = await fresh();
  fakeEngines();
  let releaseSlow: () => void = () => {};
  const slow = new Promise<void>((done) => (releaseSlow = done));
  await cite([
    { document: PDF, elements: [2] },
    { document: "doc-notizen", elements: [1] },
  ]);
  const calls = spied(mock, {
    get_document: async ({ id }) => {
      if (id === PDF) await slow;
      return mock.api.get_document({ id });
    },
  });
  render(Host);
  evidence.select(1);
  await settle();
  evidence.select(2);
  await waitFor(() => expect(view().textContent).toContain("notizen.md"));
  releaseSlow();
  await settle();
  expect(view().textContent).toContain("notizen.md");
  expect(view().textContent).not.toContain("pruefordnung.pdf");
  // The late entry is dropped before anything follows from it: no bytes asked for.
  expect(calls.document_file ?? []).toEqual([]);
});

test("file not readable with the folder reachable: second sentence, Details, Erneut prüfen once (M41, M52)", async () => {
  const mock = await fresh();
  fakeEngines();
  const refusal: ApiError = { kind: "io", message: "file content is only available online" };
  let refuse = true;
  const calls = spied(mock, {
    document_file: async (args) => {
      if (refuse) throw refusal;
      return mock.api.document_file(args);
    },
  });
  await cite([{ document: PDF, elements: [2] }]);
  render(Host);
  evidence.select(1);
  await waitFor(() =>
    expect(view().textContent).toContain(
      "Die Datei lässt sich gerade nicht lesen (etwa geöffnet, gesperrt oder nur online). Du siehst den eingelesenen Text, nicht die Seite.",
    ),
  );
  expect(view().textContent).not.toContain("nicht verbunden");
  expect(view().querySelector("mark")).not.toBeNull();
  await fireEvent.click(within(view()).getByRole("button", { name: "Details" }));
  expect(view().textContent).toContain("file content is only available online");
  refuse = false;
  const retry = within(view()).getByRole("button", { name: "Erneut prüfen" });
  await fireEvent.click(retry, { detail: 1 });
  await fireEvent.click(retry, { detail: 2 });
  await waitFor(() => expect(view().querySelector("figure.excerpt")).not.toBeNull());
  expect(calls.document_file).toHaveLength(2);
});

test("folder not reachable: reading version, folder named, Ganze Seite locked; back when reachable (M40)", async () => {
  const mock = await fresh({ scenarios: ["folder-unreachable"] });
  fakeEngines();
  const nas = (await mock.api.list_documents()).find((r) => r.path.startsWith("\\\\nas\\Archiv"));
  expect(nas).toBeDefined();
  render(Host);
  evidence.open({
    document: nas!.id,
    anchors: [],
    contentHash: nas!.content_hash,
    number: null,
    kind: null,
  });
  await waitFor(() => expect(view().textContent).toContain("Original nicht erreichbar"));
  expect(view().textContent).toContain("\\\\nas\\Archiv");
  const locked = within(view()).getByRole("button", { name: "Ganze Seite" });
  expect(locked.getAttribute("aria-disabled")).toBe("true");
  mock.disk.setReachable("\\\\nas\\Archiv", true);
  await fireEvent.click(within(view()).getByRole("button", { name: "Erneut prüfen" }));
  await waitFor(() => expect(view().textContent).not.toContain("Original nicht erreichbar"));
});

test("folder unreachable and reachable again while open: the view follows without reloading the page (M42)", async () => {
  const mock = await fresh({ scenarios: ["folder-unreachable"] });
  fakeEngines();
  const calls = spied(mock);
  const folder = String.raw`\\nas\Archiv`;
  const nas = (await mock.api.list_documents()).find((r) => r.path.startsWith(folder))!;
  const reachable = (yes: boolean) => {
    mock.disk.setReachable(folder, yes);
    mock.emit("scope_changed", {
      op: null,
      event: yes
        ? { type: "folder_available", folder }
        : {
            type: "folder_unavailable",
            folder,
            kind: "io",
            message: `cannot read folder ${folder}`,
          },
    });
  };
  reachable(true);
  await waitFor(() => expect(libraryStatus.unavailable).toEqual([]));
  render(Host);
  evidence.open({
    document: nas.id,
    anchors: [],
    contentHash: nas.content_hash,
    number: null,
    kind: null,
  });
  await waitFor(() => expect(view().querySelector("[data-whole-page]")).not.toBeNull());
  expect(view().textContent).not.toContain("Original nicht erreichbar");
  reachable(false);
  await waitFor(() => expect(view().textContent).toContain("Original nicht erreichbar"));
  expect(libraryStatus.unavailable).toEqual([folder]);
  expect(view().textContent).toContain(folder);
  reachable(true);
  await waitFor(() => expect(view().textContent).not.toContain("Original nicht erreichbar"));
  await waitFor(() => expect(view().querySelector("[data-whole-page]")).not.toBeNull());
  // Each change of the folder asked for the bytes again; the entry was read once.
  expect(calls.document_file?.length).toBe(3);
  expect(calls.get_document?.length).toBe(1);
});

test("opened from the library, then read again while open: today's state, no two blocks (M42, F-M13)", async () => {
  const mock = await fresh();
  fakeEngines();
  const calls = spied(mock);
  const record = (await mock.api.get_document({ id: PDF }))!.record;
  render(Host);
  evidence.open({
    document: PDF,
    anchors: [],
    contentHash: record.content_hash,
    number: null,
    kind: null,
  });
  await waitFor(() => expect(view().querySelector("[data-whole-page]")).not.toBeNull());
  const reads = calls.get_document!.length;
  mock.disk.modify(record.path);
  await mock.api.sync({ op: "viewer-test", mode: "normal" });
  await mock.whenIdle();
  await waitFor(() => expect(calls.get_document!.length).toBeGreaterThan(reads));
  await waitFor(() => expect(view().querySelector("[data-whole-page]")).not.toBeNull());
  await settle();
  expect(view().textContent).not.toContain("veraltet");
  expect(within(view()).queryByRole("heading", { name: "Zitiert bei der Antwort" })).toBeNull();
  expect(within(view()).queryByRole("heading", { name: "Jetzt an dieser Stelle" })).toBeNull();
});

test("removed from the library: sentence with the quoted text, no Datei öffnen (M39)", async () => {
  const mock = await fresh();
  fakeEngines();
  await cite([{ document: PDF, elements: [2] }]);
  spied(mock, { get_document: async () => null });
  render(Host);
  evidence.select(1);
  await waitFor(() =>
    expect(view().textContent).toContain("Die Quelle ist nicht mehr in der Bibliothek."),
  );
  expect(view().querySelector("blockquote")?.textContent).toBe(evidence.sources[0].chunk.text);
  expect(within(view()).queryByRole("button", { name: "Datei öffnen" })).toBeNull();
  expect(within(view()).queryByRole("button", { name: "Im Ordner zeigen" })).toBeNull();
  expect(within(view()).queryByRole("button", { name: "Ganze Seite" })).toBeNull();
});

test("changed on disk, not yet read again: two blocks, quoted dashed, now on today's bytes (M36)", async () => {
  await fresh({ scenarios: ["stale-sources"] });
  fakeEngines();
  await cite([{ document: PDF, elements: [2] }]);
  render(Host);
  evidence.select(1);
  await waitFor(() =>
    expect(within(view()).getByRole("heading", { name: "veraltet" })).toBeTruthy(),
  );
  expect(within(view()).getByRole("heading", { name: "Zitiert bei der Antwort" })).toBeTruthy();
  expect(within(view()).getByRole("heading", { name: "Jetzt an dieser Stelle" })).toBeTruthy();
  expect(view().querySelector("blockquote.dashed")).not.toBeNull();
  await waitFor(() => expect(view().querySelector("figure.excerpt")).not.toBeNull());
  expect(view().textContent).toContain("Hier kann jetzt anderer Text stehen.");
});

test("changed and read again (old hash): two blocks; opened from the library: none (M37, F-M13)", async () => {
  const mock = await fresh();
  fakeEngines();
  const before = (await mock.api.get_document({ id: PDF }))!.record;
  mock.disk.modify(before.path);
  await mock.api.sync({ op: "viewer-test", mode: "normal" });
  await mock.whenIdle();
  await settle();
  await cite([{ document: PDF, elements: [2], contentHash: before.content_hash }]);
  const { unmount } = render(Host);
  evidence.select(1);
  await waitFor(() =>
    expect(within(view()).getByRole("heading", { name: "veraltet" })).toBeTruthy(),
  );
  // Today's state at the anchors: an excerpt from today's bytes with the mark.
  await waitFor(() => expect(view().querySelector("figure.excerpt mark")).not.toBeNull());
  unmount();
  const now = (await mock.api.get_document({ id: PDF }))!.record;
  render(Host);
  evidence.open({
    document: PDF,
    anchors: [],
    contentHash: now.content_hash,
    number: null,
    kind: null,
  });
  await waitFor(() => expect(view().querySelector("[data-whole-page]")).not.toBeNull());
  expect(view().textContent).not.toContain("veraltet");
});

/**
 * PDF read again (case b): today's content has the quoted text on page 3, and page 1 at the
 * anchor says something else; the citation refers to the hash before (`OLD_HASH`).
 */
const OLD_HASH = "hash-vor-dem-einlesen";

async function movedQuote(mock: MockBackend) {
  const before = (await mock.api.get_document({ id: PDF }))!;
  const box = { left: 100, top: 200, right: 400, bottom: 240 };
  const quote = "Jedes Gerät wird einmal im Jahr geprüft.";
  const now: DocumentDetails = {
    record: before.record,
    content: {
      ...before.content!,
      elements: [
        {
          text: "Hier steht heute ein anderer Satz.",
          kind: { type: "text" },
          anchors: [{ type: "page", page: 1, bbox: box }],
        },
        {
          text: quote,
          kind: { type: "text" },
          anchors: [
            { type: "page", page: 3, bbox: { left: 72, top: 500, right: 500, bottom: 540 } },
          ],
        },
      ],
    } as Document,
  };
  return { now, box, quote };
}

test("read again, quote now on another page: the mark at the anchor's box, nothing else marked (M37)", async () => {
  const mock = await fresh();
  fakeEngines();
  const { now, box, quote } = await movedQuote(mock);
  spied(mock, { get_document: async () => structuredClone(now) });
  await cite([
    {
      document: PDF,
      anchors: [{ type: "page", page: 1, bbox: box }],
      contentHash: OLD_HASH,
      text: quote,
    },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() =>
    expect(within(view()).getByRole("heading", { name: "Jetzt an dieser Stelle" })).toBeTruthy(),
  );
  await waitFor(() => expect(view().querySelector("figure.excerpt mark.area")).not.toBeNull());
  const areas = [...view().querySelectorAll<HTMLElement>("figure.excerpt .area")];
  expect(areas).toHaveLength(1);
  const paper = areas[0].closest<HTMLElement>(".paper")!;
  expect(paper.dataset.page).toBe("1");
  expect(view().querySelector(".paper[data-page='3']")).toBeNull();
  // Position of the mark, converted back to points: the box of the anchor.
  const scale = Number(paper.dataset.scale);
  const [clipLeft, clipTop] = paper.dataset.clip!.split(" ").map(Number);
  const px = (v: string) => Number(v.replace("px", ""));
  expect(px(areas[0].style.left) / scale + clipLeft).toBeCloseTo(box.left, 3);
  expect(px(areas[0].style.top) / scale + clipTop).toBeCloseTo(box.top, 3);
  expect(px(areas[0].style.width) / scale).toBeCloseTo(box.right - box.left, 3);
  expect(px(areas[0].style.height) / scale).toBeCloseTo(box.bottom - box.top, 3);
  // The quote stands only in the first block.
  expect(view().querySelector("blockquote.dashed")?.textContent).toBe(quote);
});

test("read again and the original not readable (io): the reading version of today's content at the anchors (M37)", async () => {
  const mock = await fresh();
  fakeEngines();
  const { now, box, quote } = await movedQuote(mock);
  const calls = spied(mock, {
    get_document: async () => structuredClone(now),
    document_file: async () => {
      throw { kind: "io", message: "locked" } satisfies ApiError;
    },
  });
  await cite([
    {
      document: PDF,
      anchors: [{ type: "page", page: 1, bbox: box }],
      contentHash: OLD_HASH,
      text: quote,
    },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() =>
    expect(within(view()).getByRole("heading", { name: "Eingelesener Text" })).toBeTruthy(),
  );
  expect(within(view()).getByRole("heading", { name: "veraltet" })).toBeTruthy();
  expect(within(view()).getByRole("heading", { name: "Jetzt an dieser Stelle" })).toBeTruthy();
  const marked = [...view().querySelectorAll("mark")].map((m) => m.textContent?.trim());
  expect(marked).toEqual(["Hier steht heute ein anderer Satz."]);
  expect(calls.document_file).toHaveLength(1);
});

test("read again and failed, content null: the state of F-M9 instead of the second block, no document_file (M37)", async () => {
  const mock = await fresh();
  fakeEngines();
  const before = (await mock.api.get_document({ id: PDF }))!;
  await cite([{ document: PDF, elements: [2], contentHash: OLD_HASH }]);
  const calls = spied(mock, {
    get_document: async () => ({
      record: {
        ...before.record,
        status: { type: "failed", kind: "parse", message: "broken xref" },
      },
      content: null,
    }),
  });
  render(Host);
  evidence.select(1);
  await waitFor(() =>
    expect(view().textContent).toContain("Das Dokument ließ sich nicht einlesen."),
  );
  expect(within(view()).getByRole("heading", { name: "veraltet" })).toBeTruthy();
  expect(view().querySelector("blockquote.dashed")).not.toBeNull();
  expect(view().querySelector("figure.excerpt")).toBeNull();
  expect(view().textContent).not.toContain("Hier kann jetzt anderer Text stehen.");
  await settle();
  expect(calls.document_file).toBeUndefined();
});

test("notes are sections with a heading, never an alert (M54)", async () => {
  const mock = await fresh();
  fakeEngines();
  spied(mock, {
    document_file: async (args) => {
      if (args.id === PDF) throw { kind: "io", message: "locked" } satisfies ApiError;
      return mock.api.document_file(args);
    },
  });
  await cite([
    { document: SCAN, elements: [0] },
    { document: PDF, elements: [2] },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(view().textContent).toContain("Text aus Texterkennung."));
  expect(within(view()).queryAllByRole("alert")).toEqual([]);
  expect(view().querySelector("section.notice h3")).not.toBeNull();
  evidence.select(2);
  await waitFor(() =>
    expect(view().textContent).toContain("Die Datei lässt sich gerade nicht lesen"),
  );
  expect(within(view()).queryAllByRole("alert")).toEqual([]);
  expect(view().querySelector("section.notice h3")).not.toBeNull();
});

test("opened from the library, file changed on disk, entry without a hash: no neutral line (F-M13)", async () => {
  const mock = await fresh({ scenarios: ["stale-sources"] });
  fakeEngines();
  const details = (await mock.api.get_document({ id: PDF }))!;
  const calls = spied(mock, {
    get_document: async () => ({
      ...structuredClone(details),
      record: { ...details.record, content_hash: null },
    }),
  });
  render(Host);
  evidence.open({ document: PDF, anchors: [], contentHash: null, number: null, kind: null });
  await waitFor(() => expect(view().querySelector("[data-whole-page]")).not.toBeNull());
  await waitFor(() => expect(calls.document_file).toHaveLength(1));
  // The bytes report the change (stale-sources); still nothing to say without a hash.
  expect((await mock.api.document_file({ id: PDF })).changed).toBe(true);
  await settle();
  expect(view().textContent).not.toContain("Die Datei wurde seit dem Einlesen geändert");
});

test("open and reveal with the id; a refusal is a sentence at the button, which stays (M08, M52)", async () => {
  const mock = await fresh();
  fakeEngines();
  let refuse = true;
  const calls = spied(mock, {
    open_document: async (args) => {
      if (refuse) throw { kind: "not_found", message: "gone" } satisfies ApiError;
      return mock.api.open_document(args);
    },
  });
  await cite([{ document: PDF, elements: [2] }]);
  render(Host);
  evidence.select(1);
  const open = await screen.findByRole("button", { name: "Datei öffnen" });
  await fireEvent.click(open, { detail: 1 });
  await fireEvent.click(open, { detail: 2 });
  await waitFor(() => expect(view().textContent).toContain("Die Datei wurde nicht gefunden."));
  expect(calls.open_document).toEqual([{ id: PDF }]);
  refuse = false;
  await fireEvent.click(open, { detail: 1 });
  await waitFor(() => expect(mock.opened.map((o) => o.action)).toEqual(["open"]));
  await fireEvent.click(within(view()).getByRole("button", { name: "Im Ordner zeigen" }), {
    detail: 1,
  });
  await waitFor(() => expect(mock.opened.map((o) => o.action)).toEqual(["open", "reveal"]));
  expect(mock.opened.every((o) => o.id === PDF)).toBe(true);
});

test("bytes and paths stay: nothing in localStorage, commands get only the id (M49)", async () => {
  const mock = await fresh();
  fakeEngines();
  const calls = spied(mock);
  await cite([
    { document: PDF, elements: [2] },
    { document: SCAN, elements: [0] },
  ]);
  // The shell remembers the open evidence column; everything else would be the view's.
  const keys = () => Object.keys(localStorage).filter((k) => k !== "ragoxide.evidence-column");
  const before = keys();
  render(Host);
  evidence.select(1);
  await waitFor(() => expect(view().querySelector("figure.excerpt")).not.toBeNull());
  evidence.select(2);
  await waitFor(() => expect(calls.document_file).toHaveLength(2));
  expect(keys()).toEqual(before);
  for (const name of ["get_document", "document_file"] as const) {
    for (const args of calls[name] ?? []) expect(Object.keys(args as object)).toEqual(["id"]);
  }
});

test("an anchor that today's file no longer has: a sentence in the second block (M36)", async () => {
  await fresh({ scenarios: ["stale-sources"] });
  fakeEngines({ pdf: [{ width: 595, height: 842 }] });
  await cite([
    {
      document: PDF,
      anchors: [{ type: "page", page: 2, bbox: { left: 72, top: 80, right: 400, bottom: 120 } }],
      text: "Zitat von Seite 2",
    },
  ]);
  render(Host);
  evidence.select(1);
  await waitFor(() =>
    expect(view().textContent).toContain(
      "Diese Stelle gibt es im heutigen Stand nicht mehr (Seite 2).",
    ),
  );
  expect(within(view()).getByRole("heading", { name: "veraltet" })).toBeTruthy();
});

test("opened from the library while the file changed on disk: a neutral line, not outdated (M34, F-M13)", async () => {
  const mock = await fresh({ scenarios: ["stale-sources"] });
  fakeEngines();
  const record = (await mock.api.get_document({ id: PDF }))!.record;
  render(Host);
  evidence.open({
    document: PDF,
    anchors: [],
    contentHash: record.content_hash,
    number: null,
    kind: null,
  });
  await waitFor(() =>
    expect(view().textContent).toContain(
      "Die Datei wurde seit dem Einlesen geändert; die Suche kennt noch den vorigen Stand.",
    ),
  );
  expect(view().textContent).not.toContain("veraltet");
});
