// The built bundle behind a server with the Content Security Policy of the app (F-M1, M17,
// M18, M43, M47): pdf.js with worker, character maps, standard fonts and the substitute
// decoders from assets/pdfjs/, TIFF through utif2, all without a violation of the policy.
// The bundle is built once per worker into test-results/viewer-dist-<n>. VIEWER_MEASURE=1 measures M43 with
// ten runs each, as a measurement only. SCREENSHOT_DIR=<folder> saves a screenshot of every case.
import { execSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import type { Server } from "node:http";
import { join } from "node:path";
import { expect, type Browser, type Page } from "@playwright/test";
// @ts-expect-error plain module without types, used by the tests and from the command line
import { serve } from "./csp-server.mjs";
import {
  answerWith,
  choose,
  coverage,
  excerptDrawn,
  fixture,
  fromMock,
  install,
  marker,
  openAndAsk,
  parsed,
  testFile,
  type Fixture,
  test,
  throttle,
} from "./fixtures";

const UI = join(import.meta.dirname, "../..");
const DRAWN = "ragoxide-viewer-excerpt";
const SCREENSHOT_DIR = process.env.SCREENSHOT_DIR;
const RUNS = 10;

let server: Server;
/** Bundle and address of this worker: repeated runs in parallel do not share them (M62). */
let DIST = "";
let BASE = "";
const requested: string[] = [];
const reports: unknown[] = [];

test.describe.configure({ mode: "serial" });

test.beforeAll(async () => {
  test.setTimeout(240_000);
  DIST = join(UI, `test-results/viewer-dist-${process.env.TEST_PARALLEL_INDEX ?? 0}`);
  execSync(`pnpm exec vite build --outDir "${DIST}" --emptyOutDir`, { cwd: UI, stdio: "pipe" });
  server = await serve(DIST, 0, {
    onRequest: (path: string) => requested.push(path),
    onReport: (report: unknown) => reports.push(report),
  });
  BASE = `http://127.0.0.1:${(server.address() as { port: number }).port}/`;
});

test.afterAll(async () => {
  await new Promise((done) => server?.close(done));
});

test.beforeEach(() => {
  requested.length = 0;
  reports.length = 0;
});

/** Requested files the bundle does not have; the browser's own `/favicon.ico` aside. */
function missing(): string[] {
  return requested.filter(
    (path) => path !== "/favicon.ico" && path !== "/" && !existsSync(join(DIST, path)),
  );
}

/**
 * Errors of the page and violations of the policy reported in its console. Failed loads are
 * checked against the server log (`missing`), because the console does not name the file.
 */
function watch(page: Page): string[] {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`pageerror: ${error.message}`));
  page.on("response", (response) => {
    if (response.status() >= 400) problems.push(`${response.status()}: ${response.url()}`);
  });
  page.on("console", (message) => {
    const text = message.text();
    if (text.startsWith("Failed to load resource")) return;
    if (message.type() === "error" || /Content Security Policy/i.test(text)) {
      problems.push(`console: ${text}`);
    }
  });
  return problems;
}

async function shot(page: Page, name: string) {
  if (SCREENSHOT_DIR) {
    await page
      .locator("#evidence")
      .screenshot({ path: join(SCREENSHOT_DIR, `bundle-${name}.png`) });
  }
}

/** Opens the bundle with `doc`, cites `elements` of its parser output and asks. */
async function openCiting(page: Page, doc: Fixture, elements: number[], label: string) {
  const content = doc.content!;
  await install(page, [doc]);
  await page.goto(BASE);
  await answerWith(
    page,
    elements.map((i) => ({
      fixture: doc,
      anchors: content.elements[i].anchors,
      text: content.elements[i].text,
    })),
  );
  await openAndAsk(page, `viewer: ${label}`, null);
  await expect(marker(page, 1)).toBeVisible();
}

/**
 * Share of pixels in the drawn canvases of the first excerpt that stand out from the paper
 * (brightness more than 48 away from the most frequent one); a blank or one-coloured area: 0.
 */
async function inked(page: Page): Promise<number> {
  return page
    .locator("#evidence figure.excerpt")
    .first()
    .evaluate((figure) => {
      const counts = new Array<number>(256).fill(0);
      for (const canvas of figure.querySelectorAll("canvas")) {
        const data = canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height).data;
        for (let i = 0; i < data.length; i += 4) {
          counts[Math.round(0.299 * data[i] + 0.587 * data[i + 1] + 0.114 * data[i + 2])] += 1;
        }
      }
      const all = counts.reduce((sum, n) => sum + n, 0);
      const paper = counts.indexOf(Math.max(...counts));
      const off = counts.reduce((sum, n, level) => sum + (Math.abs(level - paper) > 48 ? n : 0), 0);
      return all ? off / all : 0;
    });
}

test("Amtsblatt page 40 in the bundle: two excerpts over the right words, no violation (F-M1, M47)", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const problems = watch(page);
  const doc = fixture("de-eu-amtsblatt-l-141-2013.pdf");
  await openCiting(page, doc, [39], "Amtsblatt");
  await choose(page, 1);
  await excerptDrawn(page);
  await expect(page.locator("#evidence figure.excerpt")).toHaveCount(2);
  const covered = await coverage(page, doc.content!.elements[39].text);
  console.log(
    `F-M1 Amtsblatt p40 bundle: ${JSON.stringify({ share: covered.share, strangers: covered.strangers })}`,
  );
  expect(covered.share).toBeGreaterThanOrEqual(0.9);
  expect(covered.strangers).toEqual([]);
  await shot(page, "amtsblatt-p40");
  expect(requested.some((path) => /pdf\.worker\.min-[\w-]+\.mjs$/.test(path))).toBe(true);
  expect(problems).toEqual([]);
  expect(missing()).toEqual([]);
  expect(reports).toEqual([]);
});

for (const name of ["ccitt-g4.pdf", "jbig2.pdf", "jpx.pdf", "frames-scan.pdf"]) {
  test(`${name} renders its image with the substitute decoders (M18, F-M1)`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    const problems = watch(page);
    const doc = fixture(name);
    await openCiting(page, doc, [1], name);
    await choose(page, 1);
    await excerptDrawn(page);
    await expect(page.locator("#evidence")).toContainText("Text aus Texterkennung");
    await expect.poll(() => inked(page), { timeout: 10_000 }).toBeGreaterThan(0.01);
    const ink = await inked(page);
    const decoders = requested.filter((path) => path.includes("/assets/pdfjs/"));
    console.log(`M18 ${name}: ${JSON.stringify({ ink, decoders })}`);
    await shot(page, name);
    expect(problems).toEqual([]);
    expect(missing()).toEqual([]);
    expect(reports).toEqual([]);
  });
}

test("JBIG2 and JPEG 2000 load their decoder from assets/pdfjs/ (M18, ADR 0218)", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  for (const [name, decoder] of [
    ["jbig2.pdf", "/assets/pdfjs/jbig2_nowasm_fallback.js"],
    ["jpx.pdf", "/assets/pdfjs/openjpeg_nowasm_fallback.js"],
  ]) {
    requested.length = 0;
    await openCiting(page, fixture(name), [1], name);
    await choose(page, 1);
    await excerptDrawn(page);
    await expect.poll(() => inked(page), { timeout: 10_000 }).toBeGreaterThan(0.01);
    expect(requested, name).toContain(decoder);
  }
  // Licences of the bundled data stand beside it (F-M26); those of the decoders go into
  // the notice file of the installer (package O), not into the bundle.
  const shipped = readdirSync(join(DIST, "assets", "pdfjs"), { recursive: true, encoding: "utf8" })
    .filter((file) => /LICENSE/.test(file))
    .map((file) => file.replaceAll("\\", "/"))
    .sort();
  expect(shipped).toEqual([
    "cmaps/LICENSE",
    "standard_fonts/LICENSE_FOXIT",
    "standard_fonts/LICENSE_LIBERATION",
  ]);
});

const OCR_TEXT = "Text aus Texterkennung. Prüf die Stelle am Bild.";
const OCR_TABLE =
  "Tabelle aus einem Scan. Zellen können falsch erkannt sein. Prüf den Wert im Bild.";

// The Berlin scan cites table a (element 5): exactly the sentence for a table (M24).
for (const [name, element, sentence] of [
  ["de-gvbl-berlin-1954-s0293.jpg", 5, OCR_TABLE],
  ["pages.tif", 4, OCR_TEXT],
  ["single.tif", 1, OCR_TEXT],
  ["ccitt-g4.tif", 1, OCR_TEXT],
  ["portrait-300dpi.png", 1, OCR_TEXT],
] as const) {
  test(`${name}: decoded and drawn with the passage (F-M1, ADR 0220)`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    const problems = watch(page);
    const doc = fixture(name);
    const anchor = doc.content!.elements[element].anchors[0];
    await openCiting(page, doc, [element], name);
    await choose(page, 1);
    await excerptDrawn(page);
    const notice = page
      .locator("#evidence")
      .getByText(/^(Text aus Texterkennung|Tabelle aus einem Scan)/);
    await expect(notice).toHaveText(sentence);
    // The page map draws the image page too (a page without problem is not a problem page).
    await expect(page.locator("#evidence nav[aria-label='Lageplan'] canvas")).toBeAttached();
    await expect.poll(() => inked(page), { timeout: 10_000 }).toBeGreaterThan(0.005);
    await shot(page, name);
    const sizes = await page.evaluate(() =>
      (
        globalThis as unknown as { __ragoxideViewer: { sizes(): unknown } }
      ).__ragoxideViewer.sizes(),
    );
    console.log(
      `F-M1 ${name}: ${JSON.stringify({ page: anchor.type === "page" ? anchor.page : null, ink: await inked(page), sizes })}`,
    );
    expect(problems).toEqual([]);
    expect(missing()).toEqual([]);
    expect(reports).toEqual([]);
  });
}

test("damaged.tif: a sentence and the reading version, no unhandled error (M19, ADR 0220)", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const problems = watch(page);
  const doc = fixture("damaged.tif", {
    content: parsed("single.tif"),
    bytes: readFileSync(testFile("damaged.tif")),
    format: "image",
  });
  // The file is single.tif with a pointer to a second page past its end: utif2 reads page 1
  // and a second, empty directory; page 1 shows, page 2 says it cannot be shown.
  await openCiting(page, doc, [1], "damaged");
  await choose(page, 1);
  await excerptDrawn(page);
  await expect(page.locator("#evidence")).toContainText("Erste Seite der Datei");
  await page.getByRole("button", { name: "Ganze Seite" }).click();
  await page.locator("#evidence input[inputmode=numeric]").fill("2");
  await page.locator("#evidence input[inputmode=numeric]").press("Enter");
  await expect(page.locator("#evidence [data-whole-page='2']")).toContainText(
    "Diese Seite lässt sich nicht zeigen",
  );
  await expect(page.locator("#evidence [data-whole-page='1'] canvas")).toBeAttached();
  await expect(page.locator("#evidence [data-whole-page='1']")).not.toContainText(
    "Diese Seite lässt sich nicht zeigen",
  );
  await shot(page, "damaged-tif");
  expect(problems.filter((p) => p.startsWith("pageerror"))).toEqual([]);
  expect(reports).toEqual([]);
});

test("PDF without embedded fonts and with a CID font: data from the bundle, no fetch (M17)", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const problems = watch(page);
  for (const [name, wanted] of [
    ["standard-fonts.pdf", /\/(Foxit|Liberation)[\w-]*\.(pfb|ttf)$/],
    ["cjk.pdf", /\.bcmap$/],
  ] as const) {
    await openCiting(page, fixture(name), [0], name);
    await choose(page, 1);
    await excerptDrawn(page);
    await expect.poll(() => inked(page), { timeout: 10_000 }).toBeGreaterThan(0.001);
    const { delivered } = await page.evaluate(() =>
      (
        globalThis as unknown as { __ragoxideViewer: { pdf(): Promise<{ delivered: string[] }> } }
      ).__ragoxideViewer.pdf(),
    );
    console.log(`M17 ${name}: ${JSON.stringify(delivered)}`);
    expect(
      delivered.some((file) => wanted.test(file)),
      name,
    ).toBe(true);
    await shot(page, name);
  }
  expect(requested.filter((path) => /\.(bcmap|pfb|ttf)$/.test(path))).toEqual([]);
  expect(problems).toEqual([]);
  expect(missing()).toEqual([]);
  expect(reports).toEqual([]);
});

test("a text format in the bundle: excerpt with mark, no violation (M47)", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const problems = watch(page);
  await page.goto(BASE);
  await answerWith(page, [await fromMock(page, "onboarding.docx", [2])]);
  await openAndAsk(page, "viewer: Text im Bundle", null);
  await choose(page, 1);
  await expect(page.locator("#evidence mark").first()).toBeVisible();
  await shot(page, "docx");
  expect(problems).toEqual([]);
  expect(missing()).toEqual([]);
  expect(reports).toEqual([]);
});

test("the built bundle has no eval and no new Function (M47)", () => {
  const offenders = readdirSync(join(DIST, "assets"), { recursive: true, encoding: "utf8" })
    .filter((file) => /\.m?js$/.test(file))
    .filter((file) =>
      /\beval\(|new Function\(/.test(readFileSync(join(DIST, "assets", file), "utf8")),
    );
  expect(offenders).toEqual([]);
});

/** Time from the click on `button` to the mark of the first drawn excerpt, in ms. */
async function timed(page: Page, n: number): Promise<number> {
  const handle = await marker(page, n).elementHandle();
  return page.evaluate(
    ([button, name]) =>
      new Promise<number>((done) => {
        performance.clearMarks(name as string);
        const start = performance.now();
        (button as HTMLElement).click();
        const look = () => {
          const mark = performance.getEntriesByName(name as string, "mark")[0];
          if (mark) done(mark.startTime - start);
          else requestAnimationFrame(look);
        };
        look();
      }),
    [handle, DRAWN] as const,
  );
}

async function run(browser: Browser): Promise<{ first: number; next: number }> {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const page = await context.newPage();
  await throttle(page);
  const doc = fixture("de-eu-amtsblatt-l-141-2013.pdf");
  await openCiting(page, doc, [39, 60], "Tempo");
  const first = await timed(page, 1);
  await excerptDrawn(page);
  const next = await timed(page, 2);
  await context.close();
  return { first, next };
}

// A measurement, not a test with a fixed limit in `pnpm e2e` (M62): runs with VIEWER_MEASURE=1
// only and reports median and maximum; the report compares them with M43.
test("tempo: first excerpt of the Amtsblatt and a further passage (M43)", async ({ browser }) => {
  test.skip(!process.env.VIEWER_MEASURE, "measurement: VIEWER_MEASURE=1");
  test.setTimeout(300_000);
  const firsts: number[] = [];
  const nexts: number[] = [];
  for (let i = 0; i < RUNS; i++) {
    const { first, next } = await run(browser);
    firsts.push(first);
    nexts.push(next);
  }
  const median = (values: number[]) =>
    [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];
  const result = {
    runs: RUNS,
    first: { median: median(firsts), max: Math.max(...firsts), all: firsts.map(Math.round) },
    next: { median: median(nexts), max: Math.max(...nexts), all: nexts.map(Math.round) },
  };
  console.log(`M43: ${JSON.stringify(result)}`);
});

// A measurement like M43 (VIEWER_MEASURE=1): "Ganzes Dokument" with 10,000 elements, time from
// the click to the mark in view, and the longest frame while scrolling (M27).
test("tempo: whole document with 10,000 elements (M27)", async ({ page }) => {
  test.skip(!process.env.VIEWER_MEASURE, "measurement: VIEWER_MEASURE=1");
  test.setTimeout(300_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  const content = {
    format: "docx",
    title: null,
    language: "de",
    source: "x",
    pages: [],
    elements: Array.from({ length: 10_000 }, (_, i) => ({
      text: `Absatz ${i + 1}. Ein Satz, der eine Zeile füllt, damit das Dokument lang wird.`,
      kind: { type: "text" },
      anchors: [{ type: "paragraph", element: i }],
    })),
  } as unknown as NonNullable<Fixture["content"]>;
  const doc = fixture("gross.docx", { content, bytes: null, format: "docx" });
  const element = content.elements[9_000];
  const shown: number[] = [];
  const frames: number[] = [];
  for (let run = 0; run < RUNS; run++) {
    await openCiting(page, doc, [9_000], `gross ${run}`);
    await choose(page, 1);
    await expect(page.locator("#evidence mark").first()).toContainText(element.text);
    shown.push(
      await page.locator("#evidence").evaluate(
        (evidence) =>
          new Promise<number>((done) => {
            const button = [...evidence.querySelectorAll("button")].find(
              (b) => b.textContent?.trim() === "Ganzes Dokument",
            )!;
            const start = performance.now();
            button.click();
            const look = () => {
              const mark = evidence.querySelector("mark");
              const all = evidence.querySelectorAll("p, li").length;
              const box = mark?.getBoundingClientRect();
              if (mark && all > 9_000 && box && box.top >= 0 && box.bottom <= innerHeight) {
                done(performance.now() - start);
              } else requestAnimationFrame(look);
            };
            requestAnimationFrame(look);
          }),
      ),
    );
    const gaps = page.evaluate(
      () =>
        new Promise<number>((done) => {
          let last = performance.now();
          let worst = 0;
          const end = last + 2_000;
          const tick = (now: number) => {
            worst = Math.max(worst, now - last);
            last = now;
            if (now < end) requestAnimationFrame(tick);
            else done(worst);
          };
          requestAnimationFrame(tick);
        }),
    );
    await page.locator("#evidence mark").first().hover();
    for (let i = 0; i < 20; i++) await page.mouse.wheel(0, i % 2 ? -1_500 : 2_000);
    frames.push(await gaps);
  }
  const median = (values: number[]) =>
    [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];
  console.log(
    `M27: ${JSON.stringify({ runs: RUNS, shown: { median: median(shown), max: Math.max(...shown), all: shown.map(Math.round) }, longestFrame: { median: median(frames), max: Math.max(...frames) } })}`,
  );
});
