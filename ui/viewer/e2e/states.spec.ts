// States of the view in the browser that the other files leave out (M60): text excerpt and
// Ganzes Dokument, a document opened from the library (also while an answer runs, W3), an
// outdated source of case (b) with an anchor today's file no longer has, a folder that comes
// back after Erneut prüfen, and a file that cannot be read, large files under the limits
// (M45), and the keyboard with what a screen reader gets (M53, M54).
// SCREENSHOT_DIR=<folder> saves a screenshot of every case.
import { join } from "node:path";
import { expect, type Page } from "@playwright/test";
import type { Anchor, MockBackend } from "$api";
import {
  answerWith,
  choose,
  excerptDrawn,
  fixture,
  fromMock,
  install,
  openAndAsk,
  tab,
  test,
  update,
  watch,
} from "./fixtures";

const SCREENSHOT_DIR = process.env.SCREENSHOT_DIR;
const evidence = (page: Page) => page.locator("#evidence");

/** Opens the library with every group of documents expanded and clicks the name `name`. */
async function fromLibrary(page: Page, name: string) {
  await page.goto("/#/library");
  const closed = page.locator("main .group .toggle[aria-expanded='false']");
  await expect(closed.first()).toBeVisible();
  while ((await closed.count()) > 0) await closed.first().click();
  await page.getByRole("button", { name, exact: true }).click();
}

async function shot(page: Page, name: string) {
  if (SCREENSHOT_DIR) {
    await evidence(page).screenshot({ path: join(SCREENSHOT_DIR, `states-${name}.png`) });
  }
}

test.beforeEach(async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
});

test("text excerpt and Ganzes Dokument: marks in reading order (M26, M27)", async ({ page }) => {
  const problems = watch(page);
  await page.goto("/");
  const citation = await fromMock(page, "onboarding.docx", [2, 4]);
  const texts = await page.evaluate(async (id) => {
    const mock = (globalThis as unknown as { __ragoxideMock: MockBackend }).__ragoxideMock;
    const details = await mock.api.get_document({ id });
    return details!.content!.elements.map((e) => e.text).filter((t) => t.trim() !== "");
  }, citation.fixture.id);
  await answerWith(page, [citation]);
  await openAndAsk(page, "viewer: Text", null);
  await choose(page, 1);
  const marks = evidence(page).locator("mark");
  await expect(marks.first()).toBeVisible();
  await expect(marks).toHaveCount(2);
  await shot(page, "text-excerpt");
  await evidence(page).getByRole("button", { name: "Ganzes Dokument" }).click();
  for (const text of [texts[0], texts.at(-1)!]) {
    await expect(evidence(page)).toContainText(text.slice(0, 40));
  }
  await expect(marks).toHaveCount(2);
  await expect(marks.first()).toBeInViewport();
  await shot(page, "text-whole-document");
  expect(problems).toEqual([]);
});

test("opened from the library: whole page from page 1, no mark, no counter (M34, F-M8)", async ({
  page,
}) => {
  const problems = watch(page);
  await fromLibrary(page, "pruefordnung.pdf");
  const whole = evidence(page).locator("[data-whole-page='1'] canvas");
  await expect(whole).toBeAttached();
  await expect(evidence(page).locator("section.viewer [role=status]")).not.toContainText(
    "Fundstelle",
  );
  await expect(evidence(page).locator("mark")).toHaveCount(0);
  await expect(evidence(page)).not.toContainText("veraltet");
  await shot(page, "library-pdf");
  await fromLibrary(page, "onboarding.docx");
  await expect(evidence(page).getByRole("button", { name: "Ausschnitt" })).toHaveCount(0);
  await expect(evidence(page).locator("mark")).toHaveCount(0);
  await expect(evidence(page).locator("section.viewer")).not.toContainText("Fundstelle");
  await shot(page, "library-docx");
  expect(problems).toEqual([]);
});

for (const [name, shown] of [
  ["pruefordnung.pdf", "[data-whole-page='1'] canvas"],
  ["onboarding.docx", "section.viewer .text"],
] as const) {
  test(`opened from the library while an answer runs: ${name} stays after the answer ends (W3)`, async ({
    page,
  }) => {
    // An answer that writes for about 16 s; the document is opened while it runs.
    test.slow();
    const problems = watch(page);
    await page.goto("/");
    const field = page.getByLabel("Frage an deine Dokumente");
    await field.fill("Wie oft wird ein Gerät geprüft? mock:slow-write");
    await page.getByRole("button", { name: "Senden" }).click();
    const running = page.getByRole("button", { name: "Abbrechen" });
    await expect(running).toBeVisible();
    await fromLibrary(page, name);
    const view = evidence(page).locator("section.viewer");
    await expect(evidence(page).locator(shown)).toBeAttached();
    await expect(view).toContainText(name);
    // Still running when the document stands: the case of W3, not an ended answer.
    await expect(running).toBeVisible();
    await expect(running).toHaveCount(0, { timeout: 60_000 });
    await expect(
      page.locator("#answer").getByRole("button", { name: "Quelle 1" }).first(),
    ).toBeVisible();
    // A moment after the end the document is still there, not the empty place.
    await page.waitForTimeout(500);
    await expect(evidence(page).locator(shown)).toBeAttached();
    await expect(view).toContainText(name);
    await expect(evidence(page)).not.toContainText("Noch keine Fundstelle gewählt");
    expect(problems).toEqual([]);
  });
}

test("outdated, case (b): both blocks, today's excerpt and a sentence for the gone anchor (M36, M37)", async ({
  page,
}) => {
  const problems = watch(page);
  await page.goto("/");
  const citation = await fromMock(page, "pruefordnung.pdf", [2]);
  const gone: Anchor = {
    type: "page",
    page: 99,
    bbox: { left: 72, top: 80, right: 400, bottom: 120 },
  };
  await page.evaluate(async (path) => {
    const mock = (globalThis as unknown as { __ragoxideMock: MockBackend }).__ragoxideMock;
    mock.disk.modify(path);
    await mock.api.sync({ op: "viewer-e2e", mode: "normal" });
    await mock.whenIdle();
  }, citation.fixture.record.path);
  // The citation keeps the hash from before the change.
  await answerWith(page, [{ ...citation, anchors: [...citation.anchors, gone] }]);
  await openAndAsk(page, "viewer: veraltet (b)", null);
  await choose(page, 1);
  await expect(evidence(page).getByRole("heading", { name: "veraltet" })).toBeVisible();
  await expect(
    evidence(page).getByRole("heading", { name: "Zitiert bei der Antwort" }),
  ).toBeVisible();
  await expect(
    evidence(page).getByRole("heading", { name: "Jetzt an dieser Stelle" }),
  ).toBeVisible();
  await excerptDrawn(page);
  await expect(evidence(page)).toContainText(
    "Diese Stelle gibt es im heutigen Stand nicht mehr (Seite 99).",
  );
  await shot(page, "stale-b");
  expect(problems).toEqual([]);
});

test("folder not reachable: reading version, then the page after Erneut prüfen (M40)", async ({
  page,
}) => {
  const problems = watch(page);
  await page.goto("/?mock-scenario=folder-unreachable");
  const citation = await fromMock(page, "\\\\nas\\archiv", [0]);
  await answerWith(page, [citation]);
  await openAndAsk(page, "viewer: Ordner", null);
  await choose(page, 1);
  await expect(evidence(page)).toContainText("Original nicht erreichbar");
  await expect(evidence(page).locator("mark").first()).toBeVisible();
  await shot(page, "unreachable");
  await page.evaluate(() => {
    const mock = (globalThis as unknown as { __ragoxideMock: MockBackend }).__ragoxideMock;
    mock.disk.setReachable("\\\\nas\\Archiv", true);
  });
  await evidence(page).getByRole("button", { name: "Erneut prüfen" }).click();
  await excerptDrawn(page);
  await expect(evidence(page)).not.toContainText("Original nicht erreichbar");
  expect(problems).toEqual([]);
});

test("file not readable: second sentence, Details, then the page after Erneut prüfen (M41)", async ({
  page,
}) => {
  const problems = watch(page);
  const doc = fixture("de-eu-amtsblatt-l-141-2013.pdf");
  const element = doc.content!.elements[39];
  const message = "file content is only available online";
  await install(page, [doc], { fileError: { kind: "io", message } });
  await page.goto("/");
  await answerWith(page, [{ fixture: doc, anchors: element.anchors, text: element.text }]);
  await openAndAsk(page, "viewer: nicht lesbar", null);
  await choose(page, 1);
  await expect(evidence(page)).toContainText(
    "Die Datei lässt sich gerade nicht lesen (etwa geöffnet, gesperrt oder nur online).",
  );
  await evidence(page).getByRole("button", { name: "Details" }).click();
  await expect(evidence(page)).toContainText(message);
  await shot(page, "file-not-readable");
  await update(page, [doc], { fileError: null });
  await evidence(page).getByRole("button", { name: "Erneut prüfen" }).click();
  await excerptDrawn(page);
  expect(problems).toEqual([]);
});

test("under the limits: 320 pages and 51 megapixels stay usable (M45)", async ({ page }) => {
  test.setTimeout(120_000);
  const problems = watch(page);
  const pdf = fixture("many-pages.pdf");
  const image = fixture("large-image.png");
  const cite = (f: typeof pdf, i: number) => ({
    fixture: f,
    anchors: f.content!.elements[i].anchors,
    text: f.content!.elements[i].text,
  });
  await install(page, [pdf, image]);
  await page.goto("/");
  await answerWith(page, [cite(pdf, 3), cite(pdf, 599), cite(image, 0)]);
  await openAndAsk(page, "viewer: groß", null);
  const took = async (step: () => Promise<void>) => {
    const start = Date.now();
    await step();
    return Date.now() - start;
  };
  const percent = evidence(page).locator("section.viewer .percent");
  const zoom = async () => {
    const before = await percent.textContent();
    await evidence(page).getByRole("button", { name: "Vergrößern" }).click();
    await expect(percent).not.toHaveText(before!);
    await excerptDrawn(page);
  };
  const scroll = async () => {
    await evidence(page).getByRole("button", { name: "Ganze Seite" }).click();
    const box = evidence(page).locator("[data-whole-page='1']");
    await expect(box.locator("canvas")).toBeAttached();
    await box.hover();
    for (let i = 0; i < 10; i++) await page.mouse.wheel(0, 600);
    await expect(
      evidence(page).locator("[data-whole-page]:has(canvas)").last(),
    ).not.toHaveAttribute("data-whole-page", "1");
    await evidence(page).getByRole("button", { name: "Ausschnitt" }).click();
  };
  const values = {
    pdfFirst: await took(async () => {
      await choose(page, 1);
      await excerptDrawn(page);
    }),
    pdfZoom: await took(zoom),
    pdfScroll: await took(scroll),
    pdfSwitch: await took(async () => {
      await choose(page, 2);
      await expect(evidence(page).locator("[data-page='300']").first()).toBeAttached();
      await excerptDrawn(page);
    }),
    imageFirst: await took(async () => {
      await choose(page, 3);
      await excerptDrawn(page);
    }),
    imageZoom: await took(zoom),
    imageWhole: await took(async () => {
      await evidence(page).getByRole("button", { name: "Ganze Seite" }).click();
      await expect(evidence(page).locator("[data-whole-page='1'] canvas").first()).toBeAttached();
      await evidence(page).getByRole("button", { name: "Ausschnitt" }).click();
    }),
    back: await took(async () => {
      await choose(page, 1);
      await excerptDrawn(page);
    }),
  };
  console.log(`M45 usable (ms): ${JSON.stringify(values)}`);
  await shot(page, "large");
  expect(problems).toEqual([]);
});

test("keyboard: every control in reading order, scroll boxes with arrows, names for a screen reader (M53, M54)", async ({
  page,
}) => {
  const problems = watch(page);
  await page.goto("/");
  const sheet = await fromMock(page, "budget.xlsx", [0]);
  await answerWith(page, [
    await fromMock(page, "pruefordnung.pdf", [2]),
    await fromMock(page, "pruefordnung.pdf", [4]),
    sheet,
  ]);
  await openAndAsk(page, "viewer: Tastatur", null);
  await choose(page, 1);
  await excerptDrawn(page);
  const view = page.getByRole("region", { name: "Dokumentansicht" });
  await expect(view).toBeVisible();
  await expect(
    view.getByRole("img", { name: /^Ausschnitt von Seite \d+: \S/ }).first(),
  ).toBeVisible();
  await expect(view.locator("figure.excerpt mark").first()).not.toHaveText("");
  await expect(view.locator("[role=alert]")).toHaveCount(0);

  /** Name of the focused element, or null once the focus has left the view. */
  const focused = () =>
    page.evaluate(() => {
      const el = document.activeElement as HTMLElement | null;
      if (!el || !el.closest("#evidence section.viewer")) return null;
      const ring = getComputedStyle(el).outlineStyle !== "none";
      const label = (el as HTMLInputElement).labels?.[0]?.textContent;
      const name = (el.getAttribute("aria-label") ?? label ?? el.textContent ?? "")
        .trim()
        .slice(0, 40);
      return `${el.tagName.toLowerCase()}:${name}:${ring ? "ring" : "no ring"}`;
    });
  const walk = async () => {
    await view.evaluate((v) => {
      const first = v.querySelector<HTMLElement>("button:not([disabled]), [tabindex='0'], input");
      first!.focus();
    });
    await tab(page, true);
    await tab(page);
    const seen: string[] = [];
    for (let i = 0; i < 40; i++) {
      const now = await focused();
      if (now === null) break;
      seen.push(now);
      await tab(page);
    }
    return seen;
  };
  const excerpt = await walk();
  console.log(`M53 excerpt: ${JSON.stringify(excerpt)}`);
  for (const name of [
    "Nächste Fundstelle",
    "Datei öffnen",
    "Im Ordner zeigen",
    "Seite 1 von",
    "Vergrößern",
    "Mehr Umgebung",
    "Ganze Seite",
  ]) {
    expect(
      excerpt.some((e) => e.includes(`:${name}`)),
      name,
    ).toBe(true);
  }
  expect(excerpt.filter((e) => e.endsWith("no ring"))).toEqual([]);
  // Fitted, "−" is locked; one step up with the keyboard unlocks it.
  await view.getByRole("button", { name: "Vergrößern" }).focus();
  await page.keyboard.press("Enter");
  await expect(view.getByRole("button", { name: "Verkleinern" })).toBeEnabled();
  await tab(page, true);
  expect(await focused()).toContain(":Verkleinern:ring");

  // Ganze Seite with the keyboard: page field, Zur Stelle, the box scrolls with the arrows.
  await view.getByRole("button", { name: "Ganze Seite" }).focus();
  await page.keyboard.press("Enter");
  const pages = view.getByRole("region", { name: "Seiten des Dokuments" });
  await expect(pages.locator("[data-whole-page='1'] canvas")).toBeAttached();
  const whole = await walk();
  console.log(`M53 whole page: ${JSON.stringify(whole)}`);
  for (const name of ["Ausschnitt", "Zoom", "Seite", "Zur Stelle", "Seiten des Dokuments"]) {
    expect(
      whole.some((e) => e.includes(`:${name}`)),
      name,
    ).toBe(true);
  }
  await pages.focus();
  const before = await pages.evaluate((box) => box.scrollTop);
  // Held 50 ms, as a hand holds a key: WebKit scrolls with the keys as an animation from
  // key down to key up, and a press of no length is lost there on the first stroke.
  await page.keyboard.press("ArrowDown", { delay: 50 });
  await page.keyboard.press("ArrowDown", { delay: 50 });
  await expect.poll(() => pages.evaluate((box) => box.scrollTop)).toBeGreaterThan(before);
  // The arrow keys scroll smoothly: wait until the box stands still before the next jump.
  const still = () =>
    pages.evaluate(
      (box) =>
        new Promise<boolean>((done) => {
          const top = box.scrollTop;
          requestAnimationFrame(() => requestAnimationFrame(() => done(box.scrollTop === top)));
        }),
    );
  await expect.poll(still).toBe(true);
  await view.getByRole("button", { name: "Zur Stelle" }).focus();
  await page.keyboard.press("Enter");
  await expect(pages.locator("mark").first()).toBeInViewport();

  // Next passage with the keyboard, then the sheet: its grid box is reachable and scrolls.
  await view.getByRole("button", { name: "Nächste Fundstelle" }).focus();
  await page.keyboard.press("Enter");
  await expect(view.locator("[role=status]")).toContainText("Fundstelle 2 von 3");
  await view.getByRole("button", { name: "Nächste Fundstelle" }).focus();
  await page.keyboard.press("Space");
  await expect(view.locator("[role=status]")).toContainText("Fundstelle 3 von 3");
  const grid = view.getByRole("region", { name: /^Blatt „/ }).first();
  await expect(grid).toBeVisible();
  const table = await walk();
  console.log(`M53 sheet: ${JSON.stringify(table)}`);
  expect(
    table.some((e) => e.includes(":Blatt „")),
    "grid box",
  ).toBe(true);
  expect(table.filter((e) => e.endsWith("no ring"))).toEqual([]);
  expect(problems).toEqual([]);
});
