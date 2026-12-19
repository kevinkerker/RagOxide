// The extensions of the shell built with package L (ADR 0148, 0182, 0184): new icons
// (L49), reset and start for tests (L50), the paused state of a level (L53), the token for
// a fixed-width font (L54) and the offline package that only copies (L57).
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { render } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import {
  backend,
  createMockBackend,
  useBackend,
  type Api,
  type MockBackend,
  type MockScenario,
  type ModelProgress,
  type ProvideModelsArgs,
  type SetupState,
} from "$api";
import {
  evidence,
  Icon,
  libraryStatus,
  removedExclusions,
  resetShell,
  setup,
  startStatus,
  workspace,
  type IconName,
} from "$shell";
import { ICONS } from "./Icon.svelte";
import * as libraryModule from "./library.svelte";
import * as setupModule from "./setup.svelte";
import * as statusModule from "./status.svelte";
import * as workspaceModule from "./workspace.svelte";

const UI = process.cwd();

let stops: (() => void)[] = [];

beforeEach(() => {
  localStorage.clear();
  resetShell();
});

afterEach(() => {
  stops.forEach((stop) => stop());
  stops = [];
});

/** Uses `mock` with a spy on `provide_models`; returns the recorded calls. */
function spied(mock: MockBackend): ProvideModelsArgs[] {
  const calls: ProvideModelsArgs[] = [];
  const api: Api = {
    ...mock.api,
    provide_models: (args) => {
      calls.push(args);
      return mock.api.provide_models(args);
    },
  };
  useBackend({ ...mock, api });
  return calls;
}

/** Starts the shell's listening (status bar, model progress) like the frame does. */
async function listening(): Promise<void> {
  stops.push(await startStatus());
}

/** Collects `model_progress` events of the mock. */
async function modelEvents(mock: MockBackend): Promise<ModelProgress[]> {
  const events: ModelProgress[] = [];
  stops.push(await mock.listen("model_progress", (event) => events.push(event)));
  return events;
}

describe("L49 icons", () => {
  /** The path of every icon before package L, held here as they were. */
  const BEFORE: Record<string, string> = {
    plus: "M12 5v14M5 12h14",
    chat: "M4 5h16v11H9l-5 4z",
    library: "M4 4h4v16H4zM10 4h4v16h-4zM15.5 5.2l3.4-.9 3.1 15.2-3.4.9z",
    settings: "M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4",
    menu: "M4 7h16M4 12h16M4 17h16",
    close: "M6 6l12 12M18 6L6 18",
    trash: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13",
    previous: "M15 6l-6 6 6 6",
    next: "M9 6l6 6-6 6",
    collapse: "M13 6l6 6-6 6M5 6l6 6-6 6",
    expand: "M11 6l-6 6 6 6M19 6l-6 6 6 6",
    document: "M6 3h8l4 4v14H6zM14 3v4h4",
  };
  const NEW: IconName[] = [
    "warning",
    "error",
    "pencil",
    "more",
    "up",
    "down",
    "arrow",
    "send",
    "stop",
    "folder",
  ];
  const ATTRIBUTES = [
    "width",
    "height",
    "viewBox",
    "fill",
    "stroke",
    "stroke-width",
    "stroke-linecap",
    "stroke-linejoin",
    "aria-hidden",
    "focusable",
  ];

  function svgOf(props: { name: IconName; size?: number; strokeWidth?: number }): SVGSVGElement {
    const { container } = render(Icon, { props });
    return container.querySelector("svg")!;
  }

  const attributes = (svg: SVGSVGElement) =>
    Object.fromEntries(ATTRIBUTES.map((name) => [name, svg.getAttribute(name)]));

  test("L49 the twelve earlier icons draw as before, with defaults and own size and stroke", () => {
    expect(Object.keys(BEFORE)).toHaveLength(12);
    for (const [name, d] of Object.entries(BEFORE)) {
      for (const [props, expected] of [
        [{}, { width: "20", height: "20", "stroke-width": "1.8" }],
        [
          { size: 16, strokeWidth: 2.5 },
          { width: "16", height: "16", "stroke-width": "2.5" },
        ],
      ] as const) {
        const svg = svgOf({ name: name as IconName, ...props });
        expect(attributes(svg), name).toEqual({
          viewBox: "0 0 24 24",
          fill: "none",
          stroke: "currentColor",
          "stroke-linecap": "round",
          "stroke-linejoin": "round",
          "aria-hidden": "true",
          focusable: "false",
          ...expected,
        });
        // Element children only: comment anchors of Svelte are not part of the drawing.
        expect(
          [...svg.children].map((c) => c.tagName.toLowerCase()),
          name,
        ).toEqual(["path"]);
        expect(svg.children[0].getAttribute("d"), name).toBe(d);
      }
    }
  });

  test("L49 the new icons exist, are hidden from screen readers; stop and more are filled", () => {
    for (const name of NEW) {
      expect(Object.keys(ICONS)).toContain(name);
      const svg = svgOf({ name });
      expect(svg.getAttribute("aria-hidden"), name).toBe("true");
      expect(svg.children.length, name).toBeGreaterThan(0);
    }
    const stop = svgOf({ name: "stop" }).children;
    expect(stop).toHaveLength(1);
    expect(
      Object.fromEntries(
        ["x", "y", "width", "height", "rx", "fill", "stroke"].map((a) => [
          a,
          stop[0].getAttribute(a),
        ]),
      ),
    ).toEqual({
      x: "6",
      y: "6",
      width: "12",
      height: "12",
      rx: "1",
      fill: "currentColor",
      stroke: "none",
    });
    const more = [...svgOf({ name: "more" }).children];
    expect(more.map((c) => [c.tagName, c.getAttribute("cx"), c.getAttribute("r")])).toEqual([
      ["circle", "5", "1.5"],
      ["circle", "12", "1.5"],
      ["circle", "19", "1.5"],
    ]);
    for (const dot of more) {
      expect(dot.getAttribute("cy")).toBe("12");
      expect(dot.getAttribute("fill")).toBe("currentColor");
      expect(dot.getAttribute("stroke")).toBe("none");
    }
    // The other new ones are paths like the earlier icons.
    for (const name of NEW.filter((n) => n !== "stop" && n !== "more")) {
      const children = [...svgOf({ name }).children];
      expect(
        children.map((c) => c.tagName.toLowerCase()),
        name,
      ).toEqual(["path"]);
      expect(children[0].getAttribute("d"), name).toBe(ICONS[name]);
    }
  });

  test("L49 stop and more do not take a given stroke width", () => {
    for (const name of ["stop", "more"] as const) {
      const thin = svgOf({ name, strokeWidth: 0.5 });
      const thick = svgOf({ name, strokeWidth: 6 });
      // The shapes are the same and carry no stroke, so the width has nothing to act on.
      expect(thick.innerHTML.replace(/<!--.*?-->/g, "")).toBe(
        thin.innerHTML.replace(/<!--.*?-->/g, ""),
      );
      for (const shape of thick.children) expect(shape.getAttribute("stroke")).toBe("none");
    }
  });

  test("L49 an unknown name is a type error (pnpm check)", () => {
    // @ts-expect-error `pnpm check` rejects a name that is not in ICONS.
    const name: IconName = "unknown-icon";
    expect(Object.keys(ICONS)).not.toContain(name);
  });
});

describe("L50 resetShell and startStatus through $shell", () => {
  test("L50 resetShell puts all four modules back to their start", async () => {
    const mock = createMockBackend({ tickMs: 0, scenarios: ["first-run", "folder-unreachable"] });
    useBackend(mock);
    await listening();
    // Chat and evidence.
    workspace.openChat("chat-example");
    workspace.setTitle("Titel");
    const chunk = (
      await mock.api.search({
        text: "Gerät geprüft",
        limit: 1,
        documents: null,
        mode: "hybrid",
      })
    )[0].chunk;
    evidence.setSources([{ number: 1, chunk, kind: "cited" }]);
    evidence.select(1);
    // Setup with a running and a paused download.
    await setup.refresh();
    mock.modelFiles.hold();
    void setup.provide(null, "balanced").catch(() => {});
    void setup.provide(null, "fast").catch(() => {});
    await vi.waitFor(() => expect(setup.level("fast")?.progress).not.toBeNull());
    await setup.cancelProvide("fast");
    expect(setup.level("fast")?.paused).not.toBeNull();
    expect(setup.level("balanced")?.downloading).toBe(true);
    setup.reportStep(3);
    setup.complete();
    // State of the library and dropped exclusions.
    mock.emit("scope_changed", {
      op: null,
      event: { type: "exclusion_removed", path: "C:\\Ablage\\Alt" },
    });
    await vi.waitFor(() => expect(libraryStatus.documents).toBeGreaterThan(0));
    expect(libraryStatus.unavailable).toEqual(["\\\\nas\\Archiv"]);
    expect(removedExclusions.paths).toEqual(["C:\\Ablage\\Alt"]);

    resetShell();

    expect(workspace.chatId).toBeNull();
    expect(workspace.title).toBeNull();
    expect(evidence.sources).toEqual([]);
    expect(evidence.selected).toBeNull();
    expect(setup.state).toBeNull();
    expect(setup.downloading).toBe(false);
    expect(setup.downloadProgress).toBeNull();
    expect(setup.step).toBe(1);
    expect(setup.completed).toBe(false);
    expect(libraryStatus.documents).toBe(0);
    expect(libraryStatus.failed).toBe(0);
    expect(libraryStatus.unavailable).toEqual([]);
    expect(libraryStatus.ingest).toBeNull();
    expect(removedExclusions.paths).toEqual([]);
    // `paused` is gone too, also once the state is there again.
    mock.modelFiles.release();
    await setup.refresh();
    expect(setup.level("fast")?.paused).toBeNull();
  });

  test("L50 only tests call resetShell; the earlier reset functions stay in their modules", () => {
    const callers: string[] = [];
    const helperImports: string[] = [];
    // Test files: `*.test.ts`, `*.spec.ts` and the helpers only they import (`testkit.*`).
    const isTest = (name: string) => /\.(test|spec)\.ts$/.test(name) || name.startsWith("testkit");
    const walk = (dir: string) => {
      for (const name of readdirSync(dir)) {
        const path = join(dir, name);
        if (["node_modules", "dist", "test-results", "playwright-report"].includes(name)) continue;
        if (statSync(path).isDirectory()) walk(path);
        else if (/\.(ts|svelte)$/.test(name) && !isTest(name)) {
          const text = readFileSync(path, "utf8");
          if (/resetShell\s*\(/.test(text) && !path.endsWith(join("shell", "reset.ts"))) {
            callers.push(path);
          }
          if (/from\s+["'][^"']*testkit/.test(text)) helperImports.push(path);
        }
      }
    };
    walk(UI);
    expect(callers).toEqual([]);
    expect(helperImports).toEqual([]);
    expect(typeof workspaceModule.resetWorkspace).toBe("function");
    expect(typeof setupModule.resetSetup).toBe("function");
    expect(typeof statusModule.resetStatus).toBe("function");
    expect(typeof libraryModule.resetLibrary).toBe("function");
    expect(statusModule.startStatus).toBe(startStatus);
    expect(workspaceModule.resetWorkspace.length).toBe(0);
    expect(setupModule.resetSetup.length).toBe(0);
    expect(statusModule.resetStatus.length).toBe(0);
    expect(libraryModule.resetLibrary.length).toBe(0);
  });

  test("L50 the tests of package L import shared code only through $api and $shell", () => {
    for (const area of ["library", "settings"]) {
      const files: string[] = [];
      const walk = (dir: string) => {
        for (const name of readdirSync(dir)) {
          const path = join(dir, name);
          if (statSync(path).isDirectory()) walk(path);
          else if (/\.(ts|svelte)$/.test(name)) files.push(path);
        }
      };
      walk(join(UI, area));
      for (const file of files) {
        expect(readFileSync(file, "utf8"), file).not.toMatch(/["']\$(shell|api)\//);
      }
    }
  });
});

describe("L53 paused state of a level", () => {
  /** A first-run mock with the shell listening; models are fetched one step at a time. */
  async function firstRun(scenarios: Parameters<typeof createMockBackend>[0] = {}) {
    const mock = createMockBackend({ tickMs: 0, scenarios: ["first-run"], ...scenarios });
    useBackend(mock);
    await listening();
    await setup.refresh();
    return mock;
  }

  /** Holds the fetches once the progress of `level` is above 0 %. */
  async function holdAbove0(mock: MockBackend, level: "fast" | "balanced" = "fast") {
    let held = false;
    stops.push(
      await mock.listen("model_progress", () => {
        if (!held && (setup.level(level)?.progress?.fraction ?? 0) > 0) {
          held = true;
          mock.modelFiles.hold();
        }
      }),
    );
    return () => held;
  }

  test("L53 (a) a cancel above 0 % keeps the progress of the moment before; (c) a new provide resumes", async () => {
    const mock = await firstRun();
    const held = await holdAbove0(mock);
    const providing = setup.provide();
    await vi.waitFor(() => expect(held()).toBe(true));
    const before = setup.level("fast")!.progress!;
    expect(before.fraction).toBeGreaterThan(0);
    await setup.cancelProvide("fast");
    await providing;
    expect(setup.level("fast")?.paused).toEqual(before);
    expect(setup.level("fast")?.downloading).toBe(false);
    // (c) A new provide clears it at its start and goes on from the part that is there.
    const again = setup.provide();
    expect(setup.level("fast")?.paused).toBeNull();
    await vi.waitFor(() => expect(setup.level("fast")?.progress).not.toBeNull());
    expect(setup.level("fast")!.progress!.doneBytes).toBeGreaterThanOrEqual(before.doneBytes);
    mock.modelFiles.release();
    await again;
    expect(setup.level("fast")?.ready).toBe(true);
    // (d) A ready level is not paused.
    expect(setup.level("fast")?.paused).toBeNull();
  });

  test("L53 (b) a cancel at 0 % gives paused with fraction 0", async () => {
    const mock = await firstRun();
    mock.modelFiles.hold();
    const providing = setup.provide();
    await vi.waitFor(() => expect(setup.level("fast")?.progress).not.toBeNull());
    expect(setup.level("fast")!.progress!.fraction).toBe(0);
    await setup.cancelProvide("fast");
    await providing;
    expect(setup.level("fast")?.paused?.fraction).toBe(0);
    expect(setup.level("fast")?.paused?.totalBytes).toBeGreaterThan(0);
  });

  test("L53 (d) an error at the level and a level made ready by another download have paused null", async () => {
    const mock = await firstRun({ scenarios: ["first-run", "download-network-error"] });
    mock.modelFiles.hold();
    void setup.provide().catch(() => {});
    await vi.waitFor(() => expect(setup.level("fast")?.progress).not.toBeNull());
    await setup.cancelProvide("fast");
    expect(setup.level("fast")?.paused).not.toBeNull();
    mock.modelFiles.release();
    await expect(setup.provide()).rejects.toMatchObject({ kind: "network" });
    expect(setup.level("fast")?.error?.kind).toBe("network");
    expect(setup.level("fast")?.paused).toBeNull();
    // Paused again, then the base equipment comes with Ausgewogen: ready, not paused.
    mock.modelFiles.hold();
    void setup.provide().catch(() => {});
    await vi.waitFor(() => expect(setup.level("fast")?.progress).not.toBeNull());
    await setup.cancelProvide("fast");
    expect(setup.level("fast")?.paused).not.toBeNull();
    mock.modelFiles.release();
    await setup.provide(null, "balanced");
    expect(setup.level("fast")?.ready).toBe(true);
    expect(setup.level("fast")?.paused).toBeNull();
  });

  test("L53 (e) overlapping downloads: cancelling one does not pause the other", async () => {
    const mock = await firstRun();
    mock.modelFiles.hold();
    const balanced = setup.provide(null, "balanced");
    const fast = setup.provide(null, "fast");
    await vi.waitFor(() => {
      expect(setup.level("fast")?.progress).not.toBeNull();
      expect(setup.level("balanced")?.progress).not.toBeNull();
    });
    await setup.cancelProvide("fast");
    await fast;
    expect(setup.level("fast")?.paused).not.toBeNull();
    expect(setup.level("balanced")?.paused).toBeNull();
    expect(setup.level("balanced")?.downloading).toBe(true);
    await setup.cancelProvide("balanced");
    await balanced;
    expect(setup.level("balanced")?.paused).not.toBeNull();
    // The fast level keeps its own value.
    expect(setup.level("fast")?.paused).not.toBeNull();
  });

  test("L53 (f) cancelProvide without a running download changes nothing", async () => {
    const mock = await firstRun();
    await setup.cancelProvide("fast");
    expect(setup.level("fast")?.paused).toBeNull();
    mock.modelFiles.hold();
    void setup.provide();
    await vi.waitFor(() => expect(setup.level("fast")?.progress).not.toBeNull());
    await setup.cancelProvide("fast");
    const paused = setup.level("fast")?.paused;
    await setup.cancelProvide("fast");
    await setup.cancelProvide("balanced");
    expect(setup.level("fast")?.paused).toEqual(paused);
    expect(setup.level("balanced")?.paused).toBeNull();
  });

  test("L53 (g) resetShell clears paused", async () => {
    const mock = await firstRun();
    mock.modelFiles.hold();
    void setup.provide();
    await vi.waitFor(() => expect(setup.level("fast")?.progress).not.toBeNull());
    await setup.cancelProvide("fast");
    expect(setup.level("fast")?.paused).not.toBeNull();
    resetShell();
    mock.modelFiles.release();
    await setup.refresh();
    expect(setup.level("fast")?.paused).toBeNull();
  });

  test("L53 (h) a cancel before the first setup_state answer of the download: paused at 0 of 0", async () => {
    const mock = createMockBackend({ tickMs: 0, scenarios: ["first-run"] });
    useBackend(mock);
    await setup.refresh();
    let release = () => {};
    const gate = new Promise<void>((resolve) => (release = resolve));
    const calls = spied(mock);
    const api = backend.api;
    useBackend({
      ...mock,
      api: { ...api, setup_state: async () => gate.then(() => api.setup_state()) },
    });
    const providing = setup.provide();
    const cancelling = setup.cancelProvide("fast");
    release();
    await cancelling;
    await providing;
    expect(calls).toEqual([]);
    expect(setup.level("fast")?.paused).toEqual({ doneBytes: 0, totalBytes: 0, fraction: 0 });
  });

  test("L53 (h) a cancel while nothing has a size (download_bytes 0): paused at 0 of 0", async () => {
    const mock = createMockBackend({ tickMs: 0, scenarios: ["first-run"] });
    // A setup_state without sizes, so the download has nothing to measure.
    const sizeless = (state: SetupState): SetupState => {
      const strip = <T extends { files: { size_bytes: number | null }[] }>(m: T): T => ({
        ...m,
        files: m.files.map((f) => ({ ...f, size_bytes: null })),
      });
      return {
        ...state,
        models: state.models.map(strip),
        download_bytes: 0,
        levels: state.levels.map((l) => ({
          ...l,
          model: l.model ? strip(l.model) : null,
          download_bytes: 0,
        })),
      };
    };
    useBackend({
      ...mock,
      api: { ...mock.api, setup_state: async () => sizeless(await mock.api.setup_state()) },
    });
    await setup.refresh();
    mock.modelFiles.hold();
    const providing = setup.provide();
    await vi.waitFor(() =>
      expect(mock.modelFiles.fetching("docling-layout-heron/layout_heron_int8.onnx")).toBe(true),
    );
    expect(setup.level("fast")?.progress).toBeNull();
    await setup.cancelProvide("fast");
    await providing;
    expect(setup.level("fast")?.paused).toEqual({ doneBytes: 0, totalBytes: 0, fraction: 0 });
  });
});

describe("L54 token for a fixed-width font", () => {
  test("L54 tokens.css has --font-mono with the stack and a comment; the README names it", () => {
    const tokens = readFileSync(join(UI, "shell", "tokens.css"), "utf8");
    expect(tokens).toMatch(
      /\/\*[^*]*(?:\*(?!\/)[^*]*)*\*\/\s*--font-mono: ui-monospace, "Cascadia Mono", Consolas, monospace;/,
    );
    const readme = readFileSync(join(UI, "README.md"), "utf8");
    const fonts = readme.slice(readme.indexOf("Schriften (ADR 0030)"));
    expect(fonts.slice(0, 1200)).toContain("--font-mono");
    // No font file comes with it.
    const fontFiles = readdirSync(join(UI, "shell", "fonts"));
    expect(fontFiles.sort()).toEqual([
      "Literata-Italic-opsz-wght.woff2",
      "Literata-opsz-wght.woff2",
      "OFL.txt",
    ]);
  });
});

describe("L57 the offline package only copies without consent (ADR 0184)", () => {
  async function prepared(scenarios: MockScenario[]) {
    const mock = createMockBackend({ tickMs: 0, scenarios });
    const calls = spied(mock);
    await setup.refresh();
    const events = await modelEvents(mock);
    return { mock, calls, events };
  }

  const downloading = (events: ModelProgress[]) =>
    events.filter((e) => e.event.status.type === "downloading");

  test("L57 (a) the package with every level gives them all, without downloading", async () => {
    const { mock, events } = await prepared(["first-run"]);
    const folder = await mock.api.pick_folder({ purpose: "offline_package", start: null });
    expect(await setup.provideFromPackage(folder!)).toEqual(["fast", "balanced", "thorough"]);
    expect(downloading(events)).toEqual([]);
    expect(events.some((e) => e.event.status.type === "copying")).toBe(true);
    resetShell();
    const other = await prepared(["first-run", "package-without-thorough"]);
    const again = await other.mock.api.pick_folder({ purpose: "offline_package", start: null });
    expect(await setup.provideFromPackage(again!)).toEqual(["fast", "balanced"]);
    expect(downloading(other.events)).toEqual([]);
  });

  test("L57 (b) a folder without the base equipment gives [], calls nothing and downloads nothing", async () => {
    const { mock, calls, events } = await prepared(["first-run"]);
    const folder = await mock.api.pick_folder({
      purpose: "offline_package",
      start: "C:\\Ablage",
    });
    expect(folder).not.toBe("E:\\RagOxide-Offline");
    expect(await mock.api.offline_package_levels({ path: folder! })).toEqual([]);
    expect(await setup.provideFromPackage(folder!)).toEqual([]);
    expect(calls).toEqual([]);
    expect(downloading(events)).toEqual([]);
    expect(setup.downloading).toBe(false);
    expect(setup.level("fast")?.ready).toBe(false);
  });

  test("L57 (c) with downloadMissing the base equipment is provided and the missing files download", async () => {
    const { mock, calls, events } = await prepared(["first-run"]);
    const folder = await mock.api.pick_folder({
      purpose: "offline_package",
      start: "C:\\Ablage",
    });
    expect(await setup.provideFromPackage(folder!, { downloadMissing: true })).toEqual(["fast"]);
    expect(calls.map((c) => [c.level, c.source])).toEqual([["fast", folder]]);
    expect(downloading(events).length).toBeGreaterThan(0);
    expect(setup.level("fast")?.ready).toBe(true);
  });

  test("L57 (d) a higher level not complete in the package is not taken, also with downloadMissing", async () => {
    const { mock, calls } = await prepared(["first-run", "package-without-thorough"]);
    const folder = await mock.api.pick_folder({ purpose: "offline_package", start: null });
    expect(await setup.provideFromPackage(folder!, { downloadMissing: true })).toEqual([
      "fast",
      "balanced",
    ]);
    expect(calls.map((c) => c.level)).toEqual(["fast", "balanced"]);
    expect(setup.level("thorough")?.ready).toBe(false);
  });
});
