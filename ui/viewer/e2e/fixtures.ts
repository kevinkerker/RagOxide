// Test documents for the browser tests of the view (ADR 0224): real files with their frozen
// parser output (testdata/parser), put into the mock backend of the page, and answers that
// cite them. Bytes go into the page as base64, because the policy forbids fetch.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test as base, type Page } from "@playwright/test";
import type { Anchor, ApiError, Document, DocumentFormat, DocumentRecord, MockBackend } from "$api";

const ROOT = join(import.meta.dirname, "../../..");
const FOLDERS = ["corpus/documents", "kb-parse/testdata", "ui/viewer/testdata"];

/**
 * The test of the view's browser tests: with VIEWER_CPU_THROTTLE=<n> every page runs with the
 * processor slowed down n times (M62, Chromium `Emulation.setCPUThrottlingRate`).
 */
export const test = base.extend({
  page: async ({ page }, use) => {
    await throttle(page);
    await use(page);
  },
});

/** Slows `page` down as VIEWER_CPU_THROTTLE asks; for pages of an own browser context. */
export async function throttle(page: Page): Promise<void> {
  const rate = Number(process.env.VIEWER_CPU_THROTTLE ?? 1);
  if (rate > 1) {
    const cdp = await page.context().newCDPSession(page);
    await cdp.send("Emulation.setCPUThrottlingRate", { rate });
  }
}

export interface Fixture {
  id: string;
  record: DocumentRecord;
  content: Document | null;
  /** Bytes of the file for PDF and image; `null` for text formats or none. */
  bytes: Buffer | null;
}

/** Path of a test file in one of the folders of ADR 0224. */
export function testFile(name: string): string {
  for (const folder of FOLDERS) {
    const path = join(ROOT, folder, name);
    try {
      readFileSync(path, { flag: "r" }).subarray(0, 1);
      return path;
    } catch {
      // next folder
    }
  }
  throw new Error(`no test file ${name}`);
}

/** The frozen parser output of `name`. */
export function parsed(name: string): Document {
  return JSON.parse(readFileSync(join(ROOT, "ui/viewer/testdata/parser", `${name}.json`), "utf8"));
}

/** A library entry with content and bytes for `name`; `overrides` change the entry. */
export function fixture(
  name: string,
  options: {
    id?: string;
    content?: Document | null;
    bytes?: Buffer | null;
    format?: DocumentFormat;
    record?: Partial<DocumentRecord>;
  } = {},
): Fixture {
  const content = options.content === undefined ? parsed(name) : options.content;
  const format = options.format ?? content?.format ?? "pdf";
  const bytes =
    options.bytes !== undefined
      ? options.bytes
      : format === "pdf" || format === "image"
        ? readFileSync(testFile(name))
        : null;
  const id = options.id ?? `fixture-${name}`;
  return {
    id,
    content,
    bytes,
    record: {
      id,
      path: `C:\\Ablage\\Prüfgrundlage\\${name}`,
      format,
      title: null,
      content_hash: `hash-${id}`,
      size_bytes: bytes?.length ?? null,
      modified_at: null,
      status: { type: "indexed", chunks: 1 },
      ...options.record,
    },
  };
}

interface PageFixture {
  record: DocumentRecord;
  content: Document | null;
  bytes: string | null;
  changed?: boolean;
  fileError?: ApiError | null;
  delayMs?: number;
}

type Extra = { changed?: boolean; fileError?: ApiError | null; delayMs?: number };

function entriesOf(fixtures: Fixture[], extra: Extra): PageFixture[] {
  return fixtures.map((f) => ({
    record: f.record,
    content: f.content,
    bytes: f.bytes ? f.bytes.toString("base64") : null,
    ...extra,
  }));
}

/** Patches the mock as soon as the app creates it (runs in the page before any script). */
function patchOnCreate(entries: PageFixture[]) {
  type G = {
    __ragoxideMock?: MockBackend;
    __viewerFixtures: Record<string, PageFixture>;
    __viewerCalls: { command: string; id: string }[];
  };
  const g = globalThis as unknown as G;
  g.__viewerFixtures = Object.fromEntries(entries.map((e) => [e.record.id, e]));
  g.__viewerCalls = [];
  let current: MockBackend | undefined;
  const patch = (mock: MockBackend) => {
    const own = g.__viewerFixtures;
    const calls = g.__viewerCalls;
    const getDocument = mock.api.get_document;
    const documentFile = mock.api.document_file;
    const listDocuments = mock.api.list_documents;
    const wait = (ms?: number) => new Promise((done) => setTimeout(done, ms ?? 0));
    mock.api.list_documents = async () => [
      ...(await listDocuments()).filter((r) => !(r.id in own)),
      ...Object.values(own).map((entry) => structuredClone(entry.record)),
    ];
    mock.api.get_document = async (args) => {
      calls.push({ command: "get_document", id: args.id });
      const entry = own[args.id];
      if (!entry) return getDocument(args);
      await wait(entry.delayMs);
      return entry.record.id in own
        ? structuredClone({ record: entry.record, content: entry.content })
        : null;
    };
    mock.api.document_file = async (args) => {
      calls.push({ command: "document_file", id: args.id });
      const entry = own[args.id];
      if (!entry) return documentFile(args);
      await wait(entry.delayMs);
      if (entry.fileError) throw entry.fileError;
      const binary = atob(entry.bytes ?? "");
      const bytes = new Uint8Array(binary.length);
      for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
      return {
        bytes: bytes.buffer,
        content_hash: entry.changed ? "changed-on-disk" : (entry.record.content_hash ?? ""),
        changed: entry.changed ?? false,
      };
    };
  };
  Object.defineProperty(g, "__ragoxideMock", {
    configurable: true,
    get: () => current,
    set: (mock: MockBackend) => {
      current = mock;
      patch(mock);
    },
  });
}

/**
 * Puts the fixtures into the mock of the page before it loads: the library list holds them,
 * `get_document` and `document_file` answer for their ids, everything else goes to the mock.
 * Call before `page.goto`.
 */
export async function install(page: Page, fixtures: Fixture[], extra: Extra = {}): Promise<void> {
  await page.addInitScript(patchOnCreate, entriesOf(fixtures, extra));
}

/** Changes or adds fixtures in the running page; the library list follows after a moment. */
export async function update(page: Page, fixtures: Fixture[], extra: Extra = {}): Promise<void> {
  await page.evaluate(
    (entries) => {
      const g = globalThis as unknown as {
        __ragoxideMock: MockBackend;
        __viewerFixtures: Record<string, PageFixture>;
      };
      for (const entry of entries) g.__viewerFixtures[entry.record.id] = entry;
      g.__ragoxideMock.emit("ingest_finished", { op: null });
    },
    entriesOf(fixtures, extra),
  );
}

/** Removes a fixture from the library: `get_document` answers `null`. */
export async function remove(page: Page, id: string): Promise<void> {
  await page.evaluate((id) => {
    const g = globalThis as unknown as {
      __ragoxideMock: MockBackend;
      __viewerFixtures: Record<string, PageFixture>;
    };
    delete g.__viewerFixtures[id];
    g.__ragoxideMock.emit("ingest_finished", { op: null });
  }, id);
}

/** Calls of `get_document` and `document_file` for fixtures since `install`. */
export async function calls(page: Page): Promise<{ command: string; id: string }[]> {
  return page.evaluate(
    () =>
      (globalThis as unknown as { __viewerCalls?: { command: string; id: string }[] })
        .__viewerCalls ?? [],
  );
}

/**
 * Coverage of the marks (M13) in the excerpts or whole pages on display: words of the text
 * layer with their centre in a marked area, compared with the words of `text`.
 */
export async function coverage(
  page: Page,
  text: string,
  element: string = text,
): Promise<{ share: number; inside: string[]; strangers: string[]; total: number }> {
  // The ticks and crosses of the TableFormer tables are the glyphs "3" and "7" of a symbol
  // font (ZapfDingbats codes) in the text layer and "✓" "✗" in the parser output: compared as one.
  const normal = (word: string) =>
    word
      .normalize("NFC")
      .toLowerCase()
      .replace(/[✓✔]/gu, "3")
      .replace(/[✗✘]/gu, "7")
      .replace(/[^\p{L}\p{N}]/gu, "");
  const wanted = text
    .split(/\s+/)
    .map(normal)
    .filter((w) => w !== "");
  const inside = await page.evaluate(async () => {
    type Hooks = {
      words(
        page: number,
      ): Promise<
        { text: string; box: { left: number; top: number; right: number; bottom: number } }[]
      >;
    };
    const hooks = (globalThis as unknown as { __ragoxideViewer: Hooks }).__ragoxideViewer;
    const found: string[] = [];
    for (const paper of document.querySelectorAll<HTMLElement>(
      "#evidence [data-page][data-scale]",
    )) {
      const areas = [...paper.querySelectorAll<HTMLElement>(":scope > .area")];
      if (areas.length === 0) continue;
      const [left, top] = (paper.dataset.clip ?? "0 0").split(" ").map(Number);
      const scale = Number(paper.dataset.scale);
      const boxes = areas.map((a) => ({
        left: a.offsetLeft,
        top: a.offsetTop,
        right: a.offsetLeft + a.offsetWidth,
        bottom: a.offsetTop + a.offsetHeight,
      }));
      for (const word of await hooks.words(Number(paper.dataset.page))) {
        const x = ((word.box.left + word.box.right) / 2 - left) * scale;
        const y = ((word.box.top + word.box.bottom) / 2 - top) * scale;
        if (boxes.some((b) => x >= b.left && x <= b.right && y >= b.top && y <= b.bottom)) {
          found.push(word.text);
        }
      }
    }
    return found;
  });
  const insideWords = inside.map(normal).filter((w) => w !== "");
  // Words split at the line end ("ver-" "antwortlich") are one word of the element: a wanted
  // word counts when it stands inside as a whole or as a run of neighbouring inside words.
  const joined = insideWords.join("");
  const pool = [...insideWords];
  let matched = 0;
  for (const word of wanted) {
    const at = pool.indexOf(word);
    if (at >= 0) pool.splice(at, 1);
    if (at >= 0 || joined.includes(word)) matched += 1;
  }
  const whole = element.split(/\s+/).map(normal).join("");
  const strangers = insideWords.filter((w) => !whole.includes(w));
  return {
    share: wanted.length ? matched / wanted.length : 0,
    inside: insideWords,
    strangers,
    total: wanted.length,
  };
}

export interface Citation {
  fixture: Fixture;
  anchors: Anchor[];
  text: string;
  headingPath?: string[];
  /** Hash the citation refers to; default the entry's hash. */
  contentHash?: string;
}

/**
 * The next question starting with "viewer:" is answered with `citations` as sources 1 to n,
 * all cited. The answer is not saved.
 */
export async function answerWith(page: Page, citations: Citation[]): Promise<void> {
  const chunks = citations.map((c, i) => ({
    id: `${c.fixture.id}#${i}`,
    text: c.text,
    language: "de",
    provenance: {
      source: {
        document_id: c.fixture.id,
        path: c.fixture.record.path,
        name: c.fixture.record.path.split("\\").pop() ?? "",
        content_hash: c.contentHash ?? c.fixture.record.content_hash ?? "",
      },
      heading_path: c.headingPath ?? [],
      anchors: c.anchors,
    },
  }));
  await page.evaluate((chunks) => {
    const mock = (globalThis as unknown as { __ragoxideMock: MockBackend }).__ragoxideMock;
    const original = mock.api.ask;
    mock.api.ask = async (args, onEvent) => {
      if (!args.question.startsWith("viewer:")) return original(args, onEvent);
      const hits = chunks.map((chunk) => ({
        chunk,
        retrieval_score: 1,
        vector_score: null,
        rerank_score: null,
      }));
      onEvent({ type: "sources", hits });
      const text = chunks.map((_, i) => `Stelle [${i + 1}].`).join(" ");
      onEvent({ type: "delta", text });
      const answer = {
        text,
        citations: chunks.map((chunk, i) => ({ number: i + 1, chunk })),
        no_sources: false,
        level: args.level,
        outcome: { type: "complete" as const },
      };
      onEvent({ type: "done", answer });
      return answer;
    };
  }, chunks);
}

export const marker = (page: Page, n: number, name = "Quelle {number}") =>
  page
    .locator("#answer")
    .getByRole("button", { name: name.replace("{number}", String(n)), exact: true });

/**
 * Clicks the marker of source `n` until the view shows it: a click while the answer is still
 * being written can hit a marker that is replaced a moment later (M62).
 */
export async function choose(page: Page, n: number, name = "Quelle {number}"): Promise<void> {
  await expect(async () => {
    await marker(page, n, name).click();
    await expect(page.locator("#evidence section.viewer [role=status]")).toContainText(
      new RegExp(`\\b${n} (von|of) `),
      { timeout: 2_000 },
    );
  }).toPass({ timeout: 30_000 });
}

/** Opens the app (with `query`), starts a new chat and asks `question`. */
export async function openAndAsk(
  page: Page,
  question: string,
  query: string | null = "",
): Promise<void> {
  if (query !== null) await page.goto(`/${query}`);
  await ask(page, question);
}

/** Asks `question` in the open chat. */
export async function ask(page: Page, question: string): Promise<void> {
  const field = page.getByLabel(/^(Frage an deine Dokumente|Question to your documents)$/);
  await expect(field).toBeVisible();
  await field.fill(question);
  await expect(field).toHaveValue(question);
  await page.getByRole("button", { name: /^(Senden|Send)$/ }).click();
  // Wait for the end of the answer: its last sources replace the selection (M62).
  await expect(
    page
      .locator("#answer")
      .getByRole("button", { name: /^(Quelle|Source) 1$/ })
      .first(),
  ).toBeVisible({ timeout: 30_000 });
  await expect(page.getByRole("button", { name: /^(Abbrechen|Cancel)$/ })).toHaveCount(0, {
    timeout: 30_000,
  });
}

/** Opens an example chat of the mock from the sidebar (wide and medium layout). */
export async function openChat(page: Page, title: string): Promise<void> {
  await page.getByRole("navigation").first().getByRole("button", { name: title }).first().click();
  await expect(page.getByRole("heading", { level: 1, name: title })).toBeVisible();
}

/** The page shows the first excerpt drawn: a canvas inside the first paper. */
export async function excerptDrawn(page: Page): Promise<void> {
  // A state, not a time: the timeout only bounds slow machines (M62, CPU throttled).
  await expect(page.locator("#evidence figure.excerpt canvas").first()).toBeAttached({
    timeout: 20_000,
  });
}

/**
 * A citation of a document of the mock itself (text formats, stale, removed, unreachable):
 * the first entry whose path ends with `find` (else starts with it), the anchors and text of
 * its `elements`; with `inNotes` slide anchors point into the notes.
 */
export async function fromMock(
  page: Page,
  find: string,
  elements: number[],
  inNotes = false,
): Promise<Citation> {
  const found = await page.evaluate(
    async ([find, elements]) => {
      const mock = (globalThis as unknown as { __ragoxideMock: MockBackend }).__ragoxideMock;
      const all = await mock.api.list_documents();
      const record =
        all.find((r) => r.path.toLowerCase().endsWith(find)) ??
        all.find((r) => r.path.toLowerCase().startsWith(find))!;
      const details = await mock.api.get_document({ id: record.id });
      const chosen = (elements as number[]).map((i) => details!.content!.elements[i]);
      return {
        record,
        anchors: chosen.flatMap((e) => e.anchors),
        text: chosen.map((e) => e.text).join("\n"),
      };
    },
    [find, elements] as const,
  );
  const anchors = inNotes
    ? found.anchors.map((a) => (a.type === "slide" ? { ...a, in_notes: true } : a))
    : found.anchors;
  const pseudo: Fixture = { id: found.record.id, record: found.record, content: null, bytes: null };
  return { fixture: pseudo, anchors, text: found.text };
}

/**
 * Tab (Shift+Tab with `back`) through every control. WebKit on macOS, like Safari and
 * WKWebView, moves the focus with Tab only between fields and lists unless the system
 * setting "Keyboard navigation" is on; Option+Tab always reaches every control.
 */
export async function tab(page: Page, back = false): Promise<void> {
  const webkit = page.context().browser()?.browserType().name() === "webkit";
  await page.keyboard.press(`${webkit ? "Alt+" : ""}${back ? "Shift+" : ""}Tab`);
}

/** Console errors, page errors, failed answers and requests to another origin (M48, M52). */
export function watch(page: Page): string[] {
  const origin = new URL(base.info().project.use.baseURL!);
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`pageerror: ${error.message}`));
  // Failed loads count by their address (response), the console line does not name it.
  page.on("console", (message) => {
    const text = message.text();
    if (message.type() === "error" && !text.startsWith("Failed to load resource")) {
      problems.push(`console: ${text}`);
    }
  });
  page.on("response", (response) => {
    if (response.status() >= 400) problems.push(`${response.status()}: ${response.url()}`);
  });
  page.on("request", (request) => {
    const url = new URL(request.url());
    if (![origin.host, ""].includes(url.host) && !url.protocol.startsWith("blob")) {
      problems.push(`request: ${request.url()}`);
    }
  });
  page.on("dialog", (dialog) => {
    problems.push(`dialog: ${dialog.message()}`);
    void dialog.dismiss();
  });
  page.on("popup", () => problems.push("popup"));
  return problems;
}
