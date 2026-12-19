// PDF in the browser (M12, M13, M15, M16, M17, M18, M60): excerpts with page map from
// chat-example and from the test documents of ADR 0224, whole pages, active content.
// SCREENSHOT_DIR=<folder> saves a screenshot of every state.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, type Page } from "@playwright/test";
import {
  answerWith,
  choose,
  coverage,
  excerptDrawn,
  fixture,
  install,
  openAndAsk,
  openChat,
  parsed,
  testFile,
  test,
} from "./fixtures";

const SCREENSHOT_DIR = process.env.SCREENSHOT_DIR;

async function shot(page: Page, name: string) {
  if (SCREENSHOT_DIR) {
    await page
      .locator("#evidence")
      .screenshot({ path: join(SCREENSHOT_DIR, `viewer-${name}.png`) });
  }
}

test("chat-example: excerpt with page map, whole page, Zur Stelle, previous and next", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/");
  await openChat(page, "Wie oft wird ein Gerät geprüft?");
  await choose(page, 2);
  await excerptDrawn(page);
  await expect(page.locator("#evidence mark")).toBeVisible();
  await expect(page.locator("#evidence nav[aria-label='Lageplan'] button")).toHaveCount(1);
  await shot(page, "chat-example");
  await page.getByRole("button", { name: "Ganze Seite" }).click();
  await expect(page.locator("#evidence [data-whole-page='1'] canvas")).toBeAttached();
  await expect(page.getByRole("button", { name: "Zur Stelle" })).toBeVisible();
  await shot(page, "chat-example-whole");
  await page.getByRole("button", { name: "Ausschnitt" }).click();
  await page.getByRole("button", { name: "Vorherige Fundstelle" }).click();
  await expect(page.locator("#evidence")).toContainText("Fundstelle 1 von");
});

test("Amtsblatt page 40, article 3 over the column break: two excerpts", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const doc = fixture("de-eu-amtsblatt-l-141-2013.pdf");
  const content = parsed("de-eu-amtsblatt-l-141-2013.pdf");
  const anchors = [...content.elements[38].anchors, ...content.elements[39].anchors];
  await install(page, [doc]);
  await page.goto("/");
  await answerWith(page, [
    { fixture: doc, anchors, text: `${content.elements[38].text}\n${content.elements[39].text}` },
  ]);
  await openAndAsk(page, "viewer: Artikel 3", null);
  await choose(page, 1);
  await excerptDrawn(page);
  await expect(page.locator("#evidence figure.excerpt")).toHaveCount(2);
  await expect(page.locator("#evidence figure.excerpt figcaption").first()).toHaveText(
    "linke Spalte",
  );
  await expect(page.locator("#evidence figure.excerpt figcaption").nth(1)).toHaveText(
    "weiter in der rechten Spalte",
  );
  const text = `${content.elements[38].text} ${content.elements[39].text}`;
  const covered = await coverage(page, text);
  console.log(
    `M13 Amtsblatt p40: ${JSON.stringify({ share: covered.share, total: covered.total, strangers: covered.strangers })}`,
  );
  expect(covered.share).toBeGreaterThanOrEqual(0.9);
  expect(covered.strangers).toEqual([]);
  await shot(page, "amtsblatt-p40");
});

/**
 * Cites the elements `indices` of `name`, one source each, and measures M13 for each; `texts`
 * gives a chunk text other than the whole element (a row group of a split table).
 */
async function measure(
  page: Page,
  name: string,
  indices: number[],
  label: string,
  texts: Record<number, string> = {},
) {
  const doc = fixture(name);
  const content = parsed(name);
  await install(page, [doc]);
  await page.goto("/");
  await answerWith(
    page,
    indices.map((i) => ({
      fixture: doc,
      anchors: content.elements[i].anchors,
      text: texts[i] ?? content.elements[i].text,
    })),
  );
  await openAndAsk(page, `viewer: ${label}`, null);
  const results = [];
  for (const [n, i] of indices.entries()) {
    await choose(page, n + 1);
    await expect(page.locator("#evidence")).toContainText(
      `Fundstelle ${n + 1} von ${indices.length}`,
    );
    await excerptDrawn(page);
    await expect(page.locator("#evidence figure.excerpt .area").first()).toBeVisible();
    const covered = await coverage(
      page,
      texts[i] ?? content.elements[i].text,
      content.elements[i].text,
    );
    results.push({
      element: i,
      share: covered.share,
      total: covered.total,
      strangers: covered.strangers,
    });
    await shot(page, `${label}-${n + 1}`);
  }
  console.log(`M13 ${label}: ${JSON.stringify(results)}`);
  for (const r of results) {
    expect.soft(r.share, `element ${r.element}`).toBeGreaterThanOrEqual(0.9);
    expect.soft(r.strangers, `element ${r.element}`).toEqual([]);
  }
}

for (let pageNumber = 1; pageNumber <= 7; pageNumber++) {
  test(`frames-text page ${pageNumber}: every element marked over its words (M13)`, async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    const content = parsed("frames-text.pdf");
    const indices = content.elements.flatMap((e, i) =>
      e.anchors.some((a) => a.type === "page" && a.page === pageNumber) ? [i] : [],
    );
    expect(indices.length).toBeGreaterThan(0);
    await measure(page, "frames-text.pdf", indices, `frames-text-p${pageNumber}`);
  });
}

test("frames-text: the boxes of expected.json mark the marker words (M13)", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const expected = JSON.parse(readFileSync(testFile("expected.json"), "utf8"))[
    "frames-text.pdf"
  ] as {
    pages: { markers: Record<string, [number, number, number, number]> }[];
  };
  const doc = fixture("frames-text.pdf");
  const citations = expected.pages.flatMap((p, i) =>
    Object.entries(p.markers).map(([word, [left, top, right, bottom]]) => ({
      fixture: doc,
      anchors: [{ type: "page" as const, page: i + 1, bbox: { left, top, right, bottom } }],
      text: word,
    })),
  );
  await install(page, [doc]);
  await page.goto("/");
  await answerWith(page, citations);
  await openAndAsk(page, "viewer: Sollboxen", null);
  const results = [];
  for (const [n, c] of citations.entries()) {
    await choose(page, n + 1);
    await expect(page.locator("#evidence")).toContainText(
      `Fundstelle ${n + 1} von ${citations.length}`,
    );
    await excerptDrawn(page);
    const covered = await coverage(page, c.text);
    results.push({
      page: c.anchors[0].page,
      word: c.text,
      share: covered.share,
      strangers: covered.strangers,
    });
  }
  console.log(`M13 expected.json: ${JSON.stringify(results)}`);
  for (const r of results) {
    expect.soft(r.share, `${r.word} p${r.page}`).toBe(1);
    expect.soft(r.strangers, `${r.word} p${r.page}`).toEqual([]);
  }
});

test("page break and split table: marks over the right words (M13)", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  // Element 16 runs from page 1 to page 2; the chunk of table 47 is a row group (header and
  // two rows) as kb-chunk cuts tables, its anchor the box of the table.
  const table = parsed("en-arxiv-2203-01017v2-tableformer.pdf").elements[47].text.split("\n");
  const rows = [table[0], table[1], table[4], table[5]].join("\n");
  await measure(page, "en-arxiv-2203-01017v2-tableformer.pdf", [16, 47], "arxiv-break-table", {
    47: rows,
  });
});

test("whole page with 320 pages: page field, Zur Stelle, only visible pages drawn (M15)", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const doc = fixture("many-pages.pdf");
  const content = parsed("many-pages.pdf");
  await install(page, [doc]);
  await page.goto("/");
  await answerWith(page, [
    { fixture: doc, anchors: content.elements[1].anchors, text: content.elements[1].text },
  ]);
  await openAndAsk(page, "viewer: viele Seiten", null);
  await choose(page, 1);
  await excerptDrawn(page);
  await page.getByRole("button", { name: "Ganze Seite" }).click();
  const field = page.locator("#evidence input[inputmode=numeric]");
  const toPassage = page.getByRole("button", { name: "Zur Stelle" });
  await expect(page.locator("#evidence [data-whole-page='1'] canvas")).toBeAttached();
  await expect(toPassage).not.toHaveClass(/filled/);
  await field.fill("150");
  await field.press("Enter");
  await expect(page.locator("#evidence [data-whole-page='150']")).toBeInViewport();
  await expect(page.locator("#evidence [data-whole-page='150'] canvas")).toBeAttached();
  await expect(toPassage).toHaveClass(/filled/);
  const drawnPages = await page
    .locator("#evidence [data-whole-page]:has(canvas)")
    .evaluateAll((pages) => pages.map((p) => Number((p as HTMLElement).dataset.wholePage)));
  console.log(`M15 drawn pages at 150: ${JSON.stringify(drawnPages)}`);
  expect(drawnPages.length).toBeLessThanOrEqual(4);
  expect(drawnPages.every((p) => p >= 148 && p <= 152)).toBe(true);
  await field.fill("999");
  await field.press("Enter");
  await expect(page.locator("#evidence")).toContainText(
    "Seite „999“ gibt es nicht. Gib eine Zahl von 1 bis 320 ein.",
  );
  await expect(page.locator("#evidence [data-whole-page='150']")).toBeInViewport();
  await shot(page, "many-pages-150");
  await toPassage.click();
  await expect(page.locator("#evidence [data-whole-page='1'] mark")).toBeInViewport();
  await expect(toPassage).not.toHaveClass(/filled/);
});

test("a page clicked in the page map opens Ganze Seite on that page (M12, F-M3)", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const doc = fixture("en-arxiv-2203-01017v2-tableformer.pdf");
  const content = parsed("en-arxiv-2203-01017v2-tableformer.pdf");
  const element = content.elements[16];
  expect(new Set(element.anchors.map((a) => (a.type === "page" ? a.page : 0)))).toEqual(
    new Set([1, 2]),
  );
  await install(page, [doc]);
  await page.goto("/");
  await answerWith(page, [{ fixture: doc, anchors: element.anchors, text: element.text }]);
  await openAndAsk(page, "viewer: Lageplan", null);
  await choose(page, 1);
  await excerptDrawn(page);
  const total = content.pages.length;
  await page
    .locator("#evidence nav[aria-label='Lageplan']")
    .getByRole("button", { name: `Seite 2 von ${total}` })
    .click();
  const field = page.locator("#evidence input[inputmode=numeric]");
  await expect(page.locator("#evidence [data-whole-page='2'] canvas")).toBeAttached();
  await expect(field).toHaveValue("2");
  // Page 2 starts at the top of the box (the scroll margin of 8 px aside).
  const offset = await page.locator("#evidence [data-whole-page='2']").evaluate((p) => {
    const box = p.closest(".box")!.getBoundingClientRect();
    return p.getBoundingClientRect().top - box.top;
  });
  expect(Math.abs(offset - 8)).toBeLessThanOrEqual(2);
  // Back and on page 1, the page of the passage: Ganze Seite opens at the passage.
  await page.getByRole("button", { name: "Ausschnitt" }).click();
  await page
    .locator("#evidence nav[aria-label='Lageplan']")
    .getByRole("button", { name: `Seite 1 von ${total}` })
    .click();
  await expect(page.locator("#evidence [data-whole-page='1'] mark").first()).toBeInViewport();
  await expect(field).toHaveValue("1");
});
