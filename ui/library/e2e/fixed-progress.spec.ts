// The place of the line over the library keeps its height (ADR 0331): nothing under the
// folder cards moves when reading in begins, waits for „Gründlich“ or ends. Measured in
// the browser against the mock with Playwright's clock, so the run stands still between
// two measurements: the y of the heading „Ausgeschlossen“ in the left column and of the
// heading „Dokumente“ (under the cards in a window of 700 px). Also the calm texts without
// a run and the bar that is no progress bar then. SCREENSHOT_DIR=<folder> saves every state.
import type { Page } from "@playwright/test";
import { expect, shot, test, type Mock } from "./checks";

const PROJECTS = String.raw`C:\Users\Beispiel\Dokumente\Projekte`;
const ABLAGE = String.raw`C:\Ablage`;

const overall = (page: Page) => page.getByRole("progressbar", { name: "Einlesen insgesamt" });
const card = (page: Page, path: string) => page.getByRole("article", { name: path });

async function open(page: Page, query: string, width: number) {
  await page.setViewportSize({ width, height: 900 });
  // The clock of the page stands from the start: only `runUntil` moves it, a scenario's
  // run and every reload of the library included. Stopped before the page exists, a
  // minute ahead of the time it was installed at, so a slow machine is never past it.
  const start = new Date("2026-12-27T10:00:00Z").getTime();
  await page.clock.install({ time: start });
  await page.clock.pauseAt(start + 60_000);
  await page.goto(`/${query}#/library`);
  await runUntil(page, () =>
    page.getByRole("heading", { level: 2, name: "Dokumente" }).isVisible(),
  );
}

/** Lets the clock of the page run on until `check` holds, a tenth of a second at a time. */
async function runUntil(page: Page, check: () => Promise<boolean>, limitSeconds = 120) {
  for (let step = 0; step < limitSeconds * 10; step++) {
    if (await check()) return;
    await page.clock.runFor(100);
  }
  throw new Error("state not reached");
}

/** The y of what stands under the folder cards. */
async function positions(page: Page): Promise<number[]> {
  const ys: number[] = [];
  for (const target of [
    page.getByRole("button", { name: /^Ausgeschlossen/ }),
    page.getByRole("heading", { level: 2, name: "Dokumente" }),
  ]) {
    const box = await target.boundingBox();
    expect(box).not.toBeNull();
    ys.push(box!.y);
  }
  return ys;
}

function same(actual: number[], expected: number[]) {
  const moved = actual.map((y, i) => Math.round((y - expected[i]) * 10) / 10);
  expect(
    moved.every((d) => Math.abs(d) <= 1),
    `moved by ${moved.join(", ")} px`,
  ).toBe(true);
}

/** The text of the line, "" while there is none (the code before ADR 0331 had none at rest). */
const lineText = async (page: Page) =>
  (await page.locator("main .overall p").allTextContents()).join("");

/** No run, no bar, and the list reloaded with nothing in progress. */
const settled = async (page: Page, failed = 0) =>
  (await page.locator("main [role=progressbar]").count()) === 0 &&
  (await page.getByRole("button", { name: "In Arbeit 0", exact: true }).count()) === 1 &&
  (await page.getByRole("button", { name: `Fehler ${failed}`, exact: true }).count()) === 1;

async function startSync(page: Page) {
  await page.evaluate(() => {
    const mock = (globalThis as unknown as { __ragoxideMock: Mock }).__ragoxideMock;
    mock.disk.addFile(String.raw`C:\Ablage\Neu\Prüfplan Kälteanlage.pdf`);
    mock.disk.addFile(String.raw`C:\Ablage\Neu\Messprotokoll.md`);
    void mock.api.sync({ op: "fixed-progress", mode: "normal" });
  });
}

for (const width of [1280, 700]) {
  test(`L65 nothing under the folder cards moves when reading in begins and ends (${width} px)`, async ({
    page,
  }) => {
    await open(page, "", width);
    await runUntil(page, () => settled(page));
    const before = await positions(page);
    await shot(page, `fixed-before-${width}`);

    await startSync(page);
    await runUntil(page, async () => (await overall(page).count()) > 0);
    same(await positions(page), before);
    await runUntil(
      page,
      async () => (await card(page, ABLAGE).getByRole("progressbar").count()) > 0,
    );
    same(await positions(page), before);
    await shot(page, `fixed-reading-${width}`);

    await runUntil(page, () => settled(page));
    same(await positions(page), before);
    // Without a run: a calm text, no progress bar, the room of the bar kept.
    expect(await lineText(page)).toBe("Alles eingelesen");
    // One line also at 700 px.
    const line = await page.locator("main .overall p").boundingBox();
    expect(line!.height).toBeLessThan(30);
    await shot(page, `fixed-after-${width}`);
  });
}

test("L65 two folders reading at start: during and after the run the same place", async ({
  page,
}) => {
  // The run brings a failed file, so „Fehlgeschlagen“ appears under the cards afterwards:
  // measured are the end of the last card and the list beside them.
  const ends = async () => {
    const box = (await card(page, PROJECTS).boundingBox())!;
    const list = (await page.getByRole("heading", { level: 2, name: "Dokumente" }).boundingBox())!;
    return [box.y + box.height, list.y];
  };
  await open(page, "?mock-scenario=ingesting", 700);
  await runUntil(
    page,
    async () => (await card(page, PROJECTS).getByRole("progressbar").count()) > 0,
  );
  const during = await ends();
  // Done: no bar left and the list reloaded (its reload waits 100 ms on the stopped clock).
  await runUntil(page, () => settled(page, 1));
  same(await ends(), during);
  expect(await lineText(page)).toBe("Einlesen ruht · 1 Datei fehlgeschlagen");
  await shot(page, "fixed-two-folders-after-700");
});

test("L65 a file that waits for „Gründlich“ moves nothing either", async ({ page }) => {
  await open(page, "?mock-scenario=ingest-paused", 1280);
  // The run starts with the first step of the clock: before it, the library at rest.
  expect(await page.locator("main [role=progressbar]").count()).toBe(0);
  const before = await positions(page);
  await runUntil(page, async () => (await overall(page).count()) > 0);
  const reading = await positions(page);
  same(reading, before);
  await runUntil(page, async () =>
    /wartet, bis „Gründlich“ fertig ist$/.test(await lineText(page)),
  );
  same(await positions(page), reading);
  await page.clock.runFor(10_000);
  same(await positions(page), reading);
  await shot(page, "fixed-paused");
});

test("L65 failed files and an empty library keep the line, with a calm text", async ({ page }) => {
  await open(page, "?mock-scenario=ingest-error", 1280);
  await runUntil(page, async () => /fehlgeschlagen$/.test(await lineText(page)));
  expect(await lineText(page)).toBe("Einlesen ruht · 1 Datei fehlgeschlagen");
  await expect(page.locator("main [role=progressbar]")).toHaveCount(0);
  await shot(page, "fixed-failed");

  const height = (await page.locator("main .overall").boundingBox())!.height;
  await page.evaluate(async () => {
    const mock = (globalThis as unknown as { __ragoxideMock: Mock }).__ragoxideMock;
    await mock.api.remove_folder({ path: "C:\\Ablage" });
  });
  await runUntil(page, async () => (await lineText(page)) === "Noch kein Ordner angemeldet");
  await expect(page.getByRole("heading", { level: 2, name: "Noch keine Dokumente" })).toBeVisible();
  expect(
    Math.abs((await page.locator("main .overall").boundingBox())!.height - height),
  ).toBeLessThanOrEqual(1);
  await shot(page, "fixed-empty");
});
