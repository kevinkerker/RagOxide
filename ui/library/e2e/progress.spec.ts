// How far the reading in is (ADR 0328) in the browser against the mock: a file waiting,
// reading page x of y, the search model at work with its chunks, the pause for
// „Gründlich“, and the line of the run without and with the time left, also in a window
// of 700 px. The clock of the page is Playwright's, so the half hour of the large manual
// passes in moments. SCREENSHOT_DIR=<folder> saves a picture of every state.
import type { Page } from "@playwright/test";
import { contrastProblems, expect, shot, test } from "./checks";

const PROJECTS = String.raw`C:\Users\Beispiel\Dokumente\Projekte`;

const row = (page: Page, name: string) =>
  page.locator("main li.row").filter({ has: page.getByRole("button", { name, exact: true }) });
const overall = (page: Page) => page.getByRole("progressbar", { name: "Einlesen insgesamt" });

async function open(page: Page, scenario: string, width = 1280) {
  await page.setViewportSize({ width, height: 900 });
  await page.clock.install();
  await page.goto(`/?mock-scenario=${scenario}#/library`);
  await expect(page.getByRole("heading", { level: 2, name: "Dokumente" })).toBeVisible();
  // Groups with work are open; the folder of the scenario may come after the fixtures.
  await expect(page.getByRole("article", { name: PROJECTS })).toBeVisible();
}

/** Lets the clock of the page run on until `check` holds, a second at a time. */
async function runUntil(page: Page, check: () => Promise<boolean>, limitSeconds = 120) {
  for (let s = 0; s < limitSeconds; s++) {
    if (await check()) return;
    await page.clock.runFor(1000);
  }
  throw new Error("state not reached");
}

const text = async (page: Page, name: string) => (await row(page, name).textContent()) ?? "";

test("L64 reading in: waiting, page x of y, the line without time left", async ({ page }) => {
  await open(page, "ingest-progress");
  await runUntil(page, async () =>
    /Liest Seite \d+ von 120/.test(await text(page, "Handbuch Kühlzelle.pdf")),
  );
  await expect(row(page, "Handbuch Kühlzelle.pdf").getByRole("progressbar")).toBeVisible();
  // The other files of the folder are in the library as queued and wait.
  await expect(row(page, "Messwerte.xlsx")).toContainText("Wartet");
  await expect(row(page, "Wartungshandbuch.pdf")).toContainText("Wartet");
  await expect(overall(page)).toHaveAttribute(
    "aria-valuetext",
    /^\d+ von \d+ Dateien · \d+ % · Restzeit wird berechnet$/,
  );
  expect(await contrastProblems(page)).toEqual([]);
  await shot(page, "progress-reading-pages");
});

test("L64 reading in: the search model with its chunks", async ({ page }) => {
  await open(page, "ingest-progress");
  await runUntil(page, async () =>
    /Suchmodell rechnet: Abschnitt [1-9]\d* von 360/.test(
      await text(page, "Handbuch Kühlzelle.pdf"),
    ),
  );
  await expect(row(page, "Handbuch Kühlzelle.pdf").getByRole("progressbar")).toBeVisible();
  await shot(page, "progress-embedding");
});

test("L64 reading in: the large manual page by page, the line with the time left", async ({
  page,
}) => {
  await open(page, "ingest-progress");
  await runUntil(page, async () =>
    /Liest Seite [\d.]+ von 22\.654/.test(await text(page, "Wartungshandbuch.pdf")),
  );
  // Twenty seconds of reading and more: the smoothed throughput gives the time left.
  await page.clock.runFor(30_000);
  await expect(overall(page)).toHaveAttribute(
    "aria-valuetext",
    /^\d+ von \d+ Dateien · \d+ % · noch etwa (\d+ h( \d+ min)?|\d+ min)$/,
  );
  expect(await contrastProblems(page)).toEqual([]);
  await shot(page, "progress-overall-with-time");
});

test("L64 reading in: a file waiting for „Gründlich“, in the row and the line", async ({
  page,
}) => {
  await open(page, "ingest-paused");
  await runUntil(page, async () =>
    (await text(page, "Handbuch Kühlzelle.pdf")).includes("Wartet, bis „Gründlich“ fertig ist"),
  );
  await expect(row(page, "Handbuch Kühlzelle.pdf").getByRole("progressbar")).toHaveCount(0);
  await expect(overall(page)).toHaveAttribute(
    "aria-valuetext",
    /^\d+ von \d+ Dateien · 0 % · wartet, bis „Gründlich“ fertig ist$/,
  );
  // A long pause changes nothing and brings no time left.
  await page.clock.runFor(60_000);
  await expect(overall(page)).toHaveAttribute("aria-valuetext", /wartet, bis „Gründlich“/);
  expect(await contrastProblems(page)).toEqual([]);
  await shot(page, "progress-paused");
});

test("L64 reading in at 700 px: the line and the rows fit without horizontal scrolling", async ({
  page,
}) => {
  await open(page, "ingest-progress", 700);
  await runUntil(page, async () =>
    /Liest Seite [\d.]+ von 22\.654/.test(await text(page, "Wartungshandbuch.pdf")),
  );
  await page.clock.runFor(30_000);
  await expect(overall(page)).toBeVisible();
  const overflow = await page.evaluate(() => {
    const main = document.querySelector("main")!;
    return main.scrollWidth - main.clientWidth;
  });
  expect(overflow).toBeLessThanOrEqual(0);
  const box = await overall(page).boundingBox();
  expect(box!.width).toBeGreaterThan(100);
  await shot(page, "progress-narrow-700");
});
