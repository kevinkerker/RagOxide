// Helpers for the component tests of the view (only test files import it): a fresh mock
// backend with the shell reset and listening, spies on commands, page sources that stand in
// for pdf.js and the image decoder (jsdom draws nothing), and sizes for the boxes that jsdom
// does not lay out.
import { configure } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, vi } from "vitest";
import {
  createMockBackend,
  useBackend,
  type Api,
  type CommandName,
  type MockBackend,
  backend,
  type Anchor,
  type MockOptions,
  type Page,
} from "$api";
import {
  evidence,
  i18n,
  libraryStatus,
  resetShell,
  setup,
  startStatus,
  type EvidenceKind,
  type EvidenceSource,
} from "$shell";
import type { Size } from "./model/geometry";
import { tooManyPixels } from "./model/limits";
import { useEngines, type PageProblem, type PageSource } from "./render/source";

configure({ asyncUtilTimeout: 10_000 });
vi.setConfig({ testTimeout: 60_000 });

let stop: (() => void) | null = null;
let current: MockBackend | null = null;

/** Waits until every synchronisation of the test has ended. */
export async function quiet(): Promise<void> {
  await current?.whenIdle();
  await vi.waitFor(
    () => {
      if (libraryStatus.ingest !== null) throw new Error("still reading");
    },
    { timeout: 30_000, interval: 10 },
  );
}

afterEach(async () => {
  await quiet();
  useEngines();
});

/** Resets the shell, starts a mock backend and the shell's listening. */
export async function fresh(options: MockOptions = {}): Promise<MockBackend> {
  stop?.();
  stop = null;
  localStorage.clear();
  localStorage.setItem("ragoxide.setup-completed", "true");
  i18n.language = options.language ?? "de";
  resetShell();
  const mock = createMockBackend({ tickMs: 0, ...options });
  current = mock;
  useBackend(mock);
  stop = await startStatus();
  await setup.refresh();
  await settle();
  return mock;
}

export type Calls = Partial<Record<CommandName, unknown[]>>;

/** Uses `mock` with commands replaced where `replace` says, recording every call. */
export function spied(mock: MockBackend, replace: Partial<Api> = {}): Calls {
  const calls: Calls = {};
  const api = Object.fromEntries(
    (Object.keys(mock.api) as CommandName[]).map((name) => {
      const own = (replace[name] ?? mock.api[name]) as (...args: unknown[]) => Promise<unknown>;
      const wrapped = (...args: unknown[]) => {
        (calls[name] ??= []).push(args[0]);
        return own(...args);
      };
      return [name, wrapped];
    }),
  ) as unknown as Api;
  useBackend({ ...mock, api });
  return calls;
}

/** Lets promises, timers of 0 ms, frames and Svelte's updates run. */
export async function settle(rounds = 5): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await new Promise((resolve) => setTimeout(resolve, 0));
    await new Promise((resolve) => requestAnimationFrame(() => resolve(null)));
    await tick();
  }
}

/** What the stand-in engines did: sources opened and released, pages drawn. */
export interface EngineLog {
  opened: number;
  released: number;
  draws: { kind: "pdf" | "image"; page: number; width: number; height: number }[];
}

export interface FakeOptions {
  /** Page sizes of every PDF; default three A4 pages. `null`: page cannot be read. */
  pdf?: (Size | null)[];
  /** Pages whose drawing fails (M19). */
  failDraw?: number[];
  /** Opening fails with this error (unknown image bytes, broken file). */
  failOpen?: Error;
  /** Opening a PDF waits for this promise (a source that arrives after the target changed). */
  gate?: Promise<void>;
}

const A4 = { width: 595, height: 842 };

/** Replaces pdf.js and the image decoder by stand-ins that draw nothing and count. */
export function fakeEngines(options: FakeOptions = {}): EngineLog {
  const log: EngineLog = { opened: 0, released: 0, draws: [] };
  const make = (
    kind: "pdf" | "image",
    sizes: (Size | null)[],
    problems: (PageProblem | null)[],
  ) => {
    log.opened += 1;
    let released = false;
    const source: PageSource = {
      kind,
      count: sizes.length,
      sizes,
      problem: (page) => (page >= 1 && page <= sizes.length ? problems[page - 1] : "decode"),
      async draw(page, canvas) {
        await Promise.resolve();
        if (options.failDraw?.includes(page)) throw new Error(`page ${page} broken`);
        log.draws.push({ kind, page, width: canvas.width, height: canvas.height });
      },
      words: async () => [],
      release() {
        if (!released) log.released += 1;
        released = true;
      },
    };
    return source;
  };
  useEngines({
    async pdf() {
      await options.gate;
      if (options.failOpen) throw options.failOpen;
      const sizes = options.pdf ?? [A4, A4, A4];
      return make(
        "pdf",
        sizes,
        sizes.map((s) => (s ? null : "decode")),
      );
    },
    async image(_bytes, pages: Page[]) {
      if (options.failOpen) throw options.failOpen;
      const sizes = pages.map((p) => ({ width: p.width, height: p.height }));
      return make(
        "image",
        sizes,
        sizes.map((s) => (tooManyPixels(s.width, s.height) ? "pixels" : null)),
      );
    },
  });
  return log;
}

/**
 * jsdom lays nothing out: every element reports `width` × `height` and the observer of
 * sizes reports once after observing, so excerpts get a width and draw.
 */
export function layout(width = 600, height = 800): void {
  Object.defineProperty(HTMLElement.prototype, "clientWidth", {
    configurable: true,
    get: () => width,
  });
  Object.defineProperty(HTMLElement.prototype, "clientHeight", {
    configurable: true,
    get: () => height,
  });
  globalThis.ResizeObserver = class {
    constructor(private callback: ResizeObserverCallback) {}
    observe() {
      queueMicrotask(() => this.callback([], this as unknown as ResizeObserver));
    }
    unobserve() {}
    disconnect() {}
  } as unknown as typeof ResizeObserver;
}

/** What a test cites: a document with the anchors of some elements, or own anchors. */
export interface Cite {
  document: string;
  elements?: number[];
  anchors?: Anchor[];
  kind?: EvidenceKind;
  /** Hash the citation refers to; default the entry's hash. */
  contentHash?: string | null;
  text?: string;
  headingPath?: string[];
}

/** Sets the sources of the answer on display (numbers 1 to n) from `cites`. */
export async function cite(cites: Cite[]): Promise<EvidenceSource[]> {
  const sources: EvidenceSource[] = [];
  for (const [i, c] of cites.entries()) {
    const details = await backend.api.get_document({ id: c.document });
    const elements = (c.elements ?? []).map((e) => details!.content!.elements[e]);
    const anchors = c.anchors ?? elements.flatMap((e) => e.anchors);
    const path = details?.record.path ?? String.raw`C:\Ablage\${c.document}`;
    sources.push({
      number: i + 1,
      kind: c.kind ?? "cited",
      chunk: {
        id: `${c.document}#${i}`,
        text: c.text ?? elements.map((e) => e.text).join("\n\n"),
        language: "de",
        provenance: {
          source: {
            document_id: c.document,
            path,
            name: path.split("\\").pop() ?? "",
            content_hash:
              c.contentHash === undefined
                ? (details?.record.content_hash ?? "")
                : (c.contentHash ?? ""),
          },
          heading_path: c.headingPath ?? [],
          anchors,
        },
      },
    });
  }
  evidence.setSources(sources);
  return sources;
}
