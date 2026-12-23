// The view in the browser beyond PDF passages (M09, M14, M16, M21, M22, M25, M32, M36, M39,
// M48, M52, M55, M57, M60): scans and EXIF, image kind by bytes, active PDF content, narrow
// window, screen scale 1.5, and every reachable state in three widths, two column widths,
// light and dark, German and English without horizontal scrolling.
// SCREENSHOT_DIR=<folder> saves a screenshot of every state.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, type Page } from "@playwright/test";
import {
  answerWith,
  choose,
  excerptDrawn,
  fixture,
  install,
  openAndAsk,
  openChat,
  parsed,
  testFile,
  test,
  throttle,
  watch,
} from "./fixtures";

const SCREENSHOT_DIR = process.env.SCREENSHOT_DIR;
const NOTES_QUERY = "Wie oft geht der Hausmeister die Fluchtwege ab?";
const evidence = (page: Page) => page.locator("#evidence");

async function shot(page: Page, name: string) {
  if (SCREENSHOT_DIR) {
    await evidence(page).screenshot({ path: join(SCREENSHOT_DIR, `views-${name}.png`) });
  }
}

test("chat-scan: scan with mark and note, Excel as grid (M24, M25)", async ({ page }) => {
  const problems = watch(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/");
  await openChat(page, "Wann war die letzte Wartung, und was kostet sie?");
  await choose(page, 1);
  await excerptDrawn(page);
  await expect(evidence(page)).toContainText("Text aus Texterkennung");
  await expect(evidence(page).locator("figure.excerpt mark.area")).toBeVisible();
  await shot(page, "chat-scan-1");
  await choose(page, 2);
  await expect(evidence(page).locator("table mark").first()).toBeVisible();
  await expect(evidence(page)).toContainText("Blatt „");
  await shot(page, "chat-scan-2");
  expect(problems).toEqual([]);
});

test("an Excel binary workbook (.xlsb) shows the grid of a sheet like .xlsx (ADR 0286)", async ({
  page,
}) => {
  const problems = watch(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  const name = "de-destatis-grunddaten-krankenhaeuser-2120611257005.xlsx";
  const content = { ...parsed(name), format: "xlsb" as const };
  const binary = fixture(name, {
    id: "fixture-xlsb",
    content,
    record: { path: String.raw`C:\Ablage\Prüfgrundlage\grunddaten.xlsb` },
  });
  await install(page, [binary]);
  await page.goto("/");
  const element = content.elements[6];
  await answerWith(page, [{ fixture: binary, anchors: element.anchors, text: element.text }]);
  await openAndAsk(page, "viewer: xlsb", null);
  await choose(page, 1);
  await expect(evidence(page).locator("table mark").first()).toBeVisible();
  await expect(evidence(page)).toContainText("grunddaten.xlsb");
  await expect(evidence(page)).toContainText("Excel · Blatt „");
  await expect(evidence(page)).not.toContainText("viewer.format");
  await shot(page, "xlsb");
  expect(problems).toEqual([]);
});

test("notes of a slide: only the notes marked, with the sentence (M32)", async ({ page }) => {
  const problems = watch(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await openAndAsk(page, NOTES_QUERY);
  await choose(page, 1);
  await expect(evidence(page)).toContainText("Zitat aus den Notizen der Folie 2");
  await expect(evidence(page).locator("mark").first()).toContainText("Notiz für die Vortragenden");
  await shot(page, "slide-notes");
  expect(problems).toEqual([]);
});

test("mock:citation-gap: margin number, marker and source row agree after renumbering (M10)", async ({
  page,
}) => {
  const problems = watch(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  // The answer cites [1] and [3]; K renumbers without a gap to 1 and 2.
  await openAndAsk(page, "Wie oft wird ein Gerät geprüft? mock:citation-gap");
  const answer = page.locator("#answer");
  await expect(answer.getByRole("button", { name: "Quelle 3", exact: true })).toHaveCount(0);
  const rows = page.locator("#evidence ul li button[aria-pressed]");
  for (const n of [1, 2]) {
    await choose(page, n);
    await excerptDrawn(page);
    const numbers = evidence(page).getByRole("img", { name: `Fundstelle von Quelle ${n}` });
    await expect(numbers.first()).toBeVisible();
    // Every number in the view is n: each box of the passage, no other source's number.
    const all = await evidence(page)
      .getByRole("img", { name: /Fundstelle von Quelle/ })
      .allTextContents();
    expect(all.length).toBe(await numbers.count());
    expect(new Set(all)).toEqual(new Set([String(n)]));
    // The selected row of the source list carries the same number and file as the view.
    const row = rows.and(page.locator("[aria-pressed=true]"));
    await expect(row.locator(".number")).toHaveText(String(n));
    const file = (await row.locator(".file").textContent())!.trim();
    await expect(evidence(page).locator("section.viewer")).toContainText(file);
    await expect(
      answer.getByRole("button", { name: `Quelle ${n}`, exact: true }).first(),
    ).toBeVisible();
  }
  expect(problems).toEqual([]);
});

test("stale sources: outdated passage in two blocks, removed one with its quote (M36, M39)", async ({
  page,
}) => {
  const problems = watch(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?mock-scenario=stale-sources");
  await openChat(page, "Was steht in den Notizen zur Prüfung?");
  await choose(page, 1);
  await expect(evidence(page).getByRole("heading", { name: "veraltet" })).toBeVisible();
  await expect(
    evidence(page).getByRole("heading", { name: "Zitiert bei der Antwort" }),
  ).toBeVisible();
  await excerptDrawn(page);
  await shot(page, "stale");
  await choose(page, 2);
  await expect(evidence(page)).toContainText("Die Quelle ist nicht mehr in der Bibliothek.");
  await shot(page, "removed");
  expect(problems).toEqual([]);
});

test("narrow window: Zur Antwort brings the answer back; wide: no such button (M09)", async ({
  page,
}) => {
  await page.setViewportSize({ width: 600, height: 900 });
  await openAndAsk(page, "Wie oft wird ein Gerät geprüft?");
  await choose(page, 1);
  const back = evidence(page).getByRole("button", { name: "Zur Antwort" });
  await expect(back).toBeInViewport();
  await shot(page, "narrow");
  await back.click();
  await expect(page.locator("#answer")).toBeInViewport();
  await page.setViewportSize({ width: 1440, height: 900 });
  await expect(evidence(page).getByRole("button", { name: "Zur Antwort" })).toHaveCount(0);
});

test("PDF with script, link and form field: nothing acts, nothing loads from outside (M16, M48)", async ({
  page,
}) => {
  const problems = watch(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  const doc = fixture("active-content.pdf");
  const content = parsed("active-content.pdf");
  await install(page, [doc]);
  await page.goto("/");
  await answerWith(page, [
    { fixture: doc, anchors: content.elements[0].anchors, text: content.elements[0].text },
  ]);
  await openAndAsk(page, "viewer: aktiv", null);
  const url = page.url();
  await choose(page, 1);
  await excerptDrawn(page);
  await page.getByRole("button", { name: "Ganze Seite" }).click();
  const whole = evidence(page).locator("[data-whole-page='1']");
  await expect(whole.locator("canvas")).toBeAttached();
  const box = (await whole.boundingBox())!;
  for (const [x, y] of [
    [0.3, 0.3],
    [0.5, 0.5],
    [0.3, 0.6],
  ]) {
    await page.mouse.click(box.x + box.width * x, box.y + Math.min(box.height, 700) * y);
  }
  await page.waitForLoadState("networkidle");
  expect(page.url()).toBe(url);
  // No form, link or annotation layer inside the page: pdf.js draws the page only.
  await expect(whole.locator("input, select, textarea, a, section, .annotationLayer")).toHaveCount(
    0,
  );
  await shot(page, "active-content");
  expect(problems).toEqual([]);
});

test("EXIF orientation 6: the page as shown, boxes in its pixels (M21)", async ({ page }) => {
  const problems = watch(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  for (const name of ["exif6-150dpi.jpg", "exif6-nodpi.jpg"]) {
    const doc = fixture(name);
    const content = parsed(name);
    const index = content.elements.findIndex(
      (e) => e.kind.type !== "furniture" && e.text.trim() !== "",
    );
    await install(page, [doc]);
    await page.goto("/");
    await answerWith(page, [
      {
        fixture: doc,
        anchors: content.elements[index].anchors,
        text: content.elements[index].text,
      },
    ]);
    await openAndAsk(page, `viewer: ${name}`, null);
    await choose(page, 1);
    await excerptDrawn(page);
    const sizes = await page.evaluate(() =>
      (
        globalThis as unknown as { __ragoxideViewer: { sizes(): unknown } }
      ).__ragoxideViewer.sizes(),
    );
    expect(sizes).toEqual([{ width: 1754, height: 1240 }]);
    await shot(page, name);
  }
  expect(problems).toEqual([]);
});

test("image kind from the bytes, not the name (M22)", async ({ page }) => {
  // Five answers with an image each, one after another: with the CPU slowed down and many
  // workers this takes longer than the budget of one test (M62).
  test.slow();
  await page.setViewportSize({ width: 1440, height: 900 });
  const png = readFileSync(testFile("portrait-300dpi.png"));
  const jpeg = readFileSync(testFile("exif6-nodpi.jpg"));
  const tiff = readFileSync(testFile("single.tif"));
  const bigTiff = Buffer.concat([Buffer.from([0x49, 0x49, 0x2b, 0x00]), Buffer.alloc(64)]);
  const cases = [
    { name: "eigentlich-png.tif", bytes: png, from: "portrait-300dpi.png", drawn: true },
    { name: "eigentlich-jpeg.png", bytes: jpeg, from: "exif6-nodpi.jpg", drawn: true },
    { name: "eigentlich-tiff.jpg", bytes: tiff, from: "single.tif", drawn: true },
    {
      name: "unbekannt.png",
      bytes: Buffer.from("not an image at all"),
      from: "single.tif",
      drawn: false,
    },
    { name: "gross.tif", bytes: bigTiff, from: "single.tif", drawn: false },
  ];
  for (const c of cases) {
    const doc = fixture(c.name, { content: parsed(c.from), bytes: c.bytes, format: "image" });
    const content = doc.content!;
    const index = content.elements.findIndex((e) => e.text.trim() !== "");
    await install(page, [doc]);
    await page.goto("/");
    await answerWith(page, [
      {
        fixture: doc,
        anchors: content.elements[index].anchors,
        text: content.elements[index].text,
      },
    ]);
    await openAndAsk(page, `viewer: ${c.name}`, null);
    await choose(page, 1);
    if (c.drawn) await excerptDrawn(page);
    else
      await expect(evidence(page)).toContainText(
        "Das Bildformat wird nicht erkannt. Du siehst den eingelesenen Text.",
      );
  }
});

test("screen scale 1.5: canvas pixels at least CSS size × 1.5 (M14)", async ({ browser }) => {
  const context = await browser.newContext({
    deviceScaleFactor: 1.5,
    viewport: { width: 1440, height: 900 },
  });
  const page = await context.newPage();
  await throttle(page);
  await page.goto("/");
  await openChat(page, "Wie oft wird ein Gerät geprüft?");
  await choose(page, 2);
  await excerptDrawn(page);
  const canvases = await evidence(page)
    .locator("canvas")
    .evaluateAll((list) =>
      list.map((c) => {
        const canvas = c as HTMLCanvasElement;
        const rect = canvas.getBoundingClientRect();
        return {
          width: canvas.width,
          height: canvas.height,
          css: rect.width,
          cssHeight: rect.height,
        };
      }),
    );
  for (const c of canvases.filter((c) => c.css > 0)) {
    expect(c.width).toBeGreaterThanOrEqual(Math.floor(c.css * 1.5) - 1);
    expect(c.width * c.height).toBeLessThanOrEqual(16_000_000);
  }
  await context.close();
});
