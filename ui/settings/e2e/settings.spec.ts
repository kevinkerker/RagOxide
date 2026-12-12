// The setup and the settings in the browser against the mock backend (Edge, ADR 0114;
// L41): first run to "Fertig" with a folder during the download, pause and resume, every
// message of L22, the offline package, the weak machine, language and colour scheme,
// "Integrität prüfen", and every state in three widths, light and dark, German and English
// (L36, L38). Every test fails on a console error or a request to another origin
// (checks.ts, L30, L33). SCREENSHOT_DIR=<folder> saves screenshots of every state.
import type { Page } from "@playwright/test";
import de from "../i18n/de.json" with { type: "json" };
import en from "../i18n/en.json" with { type: "json" };
import { checkState, expect, shot, test, type Mock } from "./checks";

const WIDTHS = { wide: 1440, medium: 960, narrow: 560 } as const;
const FAST_MODEL = "gemma-4-e2b/gemma-4-E2B-it-Q4_K_M.gguf";

const downloadButton = (page: Page) => page.getByRole("button", { name: /GB herunterladen$/ });

async function toModels(page: Page, query = "?mock-first-run") {
  await page.goto(`/${query}`);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(de.setupTitle);
  await page.getByRole("button", { name: de.computer.next }).click();
  await expect(downloadButton(page)).toBeVisible();
}

async function mockDo(page: Page, action: "hold" | "release") {
  await page.evaluate((action) => {
    const mock = (globalThis as unknown as { __ragoxideMock: Mock }).__ragoxideMock;
    mock.modelFiles[action]();
  }, action);
}

/** Holds the model fetches once the base equipment stands at 1 % or more (in the page). */
async function holdAbove0(page: Page) {
  await page.evaluate(async () => {
    const mock = (globalThis as unknown as { __ragoxideMock: Mock }).__ragoxideMock as Mock & {
      listen: (name: string, handler: () => void) => Promise<unknown>;
    };
    const shell = (
      globalThis as unknown as {
        __ragoxideShell: {
          setup: { level: (l: string) => { progress: { fraction: number } | null } | null };
        };
      }
    ).__ragoxideShell;
    let held = false;
    await mock.listen("model_progress", () => {
      if (held || (shell.setup.level("fast")?.progress?.fraction ?? 0) < 0.01) return;
      held = true;
      mock.modelFiles.hold();
    });
  });
}

test("L17 L19 L21 L24 first run to „Fertig“ with a folder during the download; the bar is the entry's value", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await toModels(page);
  await shot(page, "consent");
  await holdAbove0(page);
  await downloadButton(page).click();
  const bar = page.getByRole("progressbar", { name: de.models.progressLabel });
  await expect(bar).toBeVisible();
  // The setup entry of the shell shows the same step and value as the page.
  const entry = page.getByRole("link", { name: /Einrichtung/ });
  await expect(entry).toContainText(/Schritt 3 von 3 · \d+ %/);
  await expect
    .poll(async () => {
      const value = await bar.getAttribute("aria-valuenow");
      const shown = (await entry.textContent())?.match(/(\d+) %/)?.[1];
      return value !== null && value === shown && Number(value) > 0;
    })
    .toBe(true);
  await expect(page.getByText(/Wird geladen: \d+ %/)).toBeVisible();
  await shot(page, "downloading");
  // Step 3 meanwhile: register a folder.
  await page.getByRole("button", { name: de.folder.add }).click();
  const folders = page.getByRole("list", { name: de.folder.listLabel });
  await expect(folders).toContainText(String.raw`C:\Users\Beispiel\Dokumente\Projekte`);
  await mockDo(page, "release");
  await expect(page.getByText(de.ready)).toBeVisible({ timeout: 30_000 });
  await shot(page, "ready");
  await page.getByRole("button", { name: de.finish }).click();
  await expect(page).toHaveURL(/#\/library$/);
  await expect(page.getByRole("link", { name: /Einrichtung/ })).toHaveCount(0);
});

test("L21 L25 pause and resume: „Angehalten bei n %“, the download goes on from its part", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await toModels(page);
  await holdAbove0(page);
  await downloadButton(page).click();
  const bar = page.getByRole("progressbar", { name: de.models.progressLabel });
  await expect.poll(async () => Number(await bar.getAttribute("aria-valuenow"))).toBeGreaterThan(0);
  await page.getByRole("button", { name: de.models.pause }).click();
  const paused = page.getByText(/Angehalten bei (\d+) %/);
  await expect(paused).toBeVisible();
  const at = Number((await paused.textContent())!.match(/(\d+) %/)![1]);
  await shot(page, "paused");
  // Leave and come back: still paused.
  await page.getByRole("link", { name: "Bibliothek" }).click();
  await page.getByRole("link", { name: /Einrichtung/ }).click();
  await expect(page.getByText(`Angehalten bei ${at} %`)).toBeVisible();
  await mockDo(page, "release");
  await page.getByRole("button", { name: de.models.resume }).click();
  // The first value after resuming is not below the paused one.
  await expect
    .poll(async () => Number((await bar.getAttribute("aria-valuenow")) ?? -1))
    .toBeGreaterThanOrEqual(at);
  await expect(page.getByText(de.ready)).toBeVisible({ timeout: 30_000 });
});

for (const [scenario, check] of [
  ["download-network-error", /Hugging Face und GitHub/],
  ["download-checksum-error", /beschädigt und wurde gelöscht/],
  ["download-disk-full", /Für den Rest fehlen/],
  ["models-without-source", /noch nicht zum Download bereit/],
] as const) {
  test(`L22 the message for ${scenario}`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await toModels(page, `?mock-scenario=${scenario}`);
    if (scenario === "download-disk-full") {
      await expect(page.getByRole("region", { name: de.models.spaceHeading })).toContainText(
        "Es fehlen mindestens 1,5 GB",
      );
      await shot(page, "disk-full-warning");
    }
    await downloadButton(page).click();
    const card = page.getByRole("region", { name: de.error.heading });
    await expect(card).toContainText(check, { timeout: 30_000 });
    await card.getByRole("button", { name: de.details }).click();
    await shot(page, `error-${scenario}`);
    if (scenario !== "models-without-source") {
      const again = card.getByRole("button", {
        name: scenario === "download-checksum-error" ? de.error.reload : de.models.resume,
      });
      await again.click();
      await expect(page.getByText(de.ready)).toBeVisible({ timeout: 30_000 });
    } else {
      await expect(card).not.toContainText(/Verbindung|Netz|Störung/);
      await card.getByRole("button", { name: de.package.choose }).click();
      await expect(page.getByText("Übernommen: Schnell, Ausgewogen, Gründlich")).toBeVisible({
        timeout: 30_000,
      });
    }
  });
}

test("L22 L23 a damaged file in the offline package: its own text, never the same package again", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await toModels(page);
  await page.evaluate((key) => {
    const mock = (globalThis as unknown as { __ragoxideMock: Mock }).__ragoxideMock;
    mock.modelFiles.failChecksumOnce(key);
  }, FAST_MODEL);
  await page.getByRole("button", { name: de.package.choose }).click();
  const text = page.getByText(de.error.checksumPackage).first();
  await expect(text).toBeVisible({ timeout: 30_000 });
  await shot(page, "package-damaged");
  // To the library and back: the text stays.
  await page.getByRole("link", { name: "Bibliothek" }).click();
  await page.getByRole("link", { name: /Einrichtung/ }).click();
  await expect(page.getByText(de.error.checksumPackage).first()).toBeVisible();
  await page.getByRole("button", { name: de.error.fromNetwork }).first().click();
  await expect(page.getByText(de.ready)).toBeVisible({ timeout: 30_000 });
});

test("L23 the offline package without Gründlich: copy progress, then „Schnell“ and „Ausgewogen“", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await toModels(page, "?mock-scenario=first-run,package-without-thorough");
  await page.getByRole("button", { name: de.package.choose }).click();
  await expect(page.getByRole("progressbar", { name: de.package.progressLabel })).toBeVisible();
  await shot(page, "package-copying");
  await expect(page.getByText("Übernommen: Schnell, Ausgewogen")).toBeVisible({ timeout: 30_000 });
  await expect(page.getByRole("region", { name: de.error.heading })).toHaveCount(0);
  await shot(page, "package-done");
});

test("L18 L19 L23 a weak machine: warning card, „Trotzdem …“, no ranking model, only „Schnell“ from the package", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?mock-scenario=weak-machine");
  const card = page.getByRole("region", { name: de.computer.weakHeading });
  await expect(card).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page.getByRole("button", { name: de.computer.next })).toHaveCount(0);
  await shot(page, "weak-machine");
  await page.getByRole("button", { name: de.computer.anyway }).click();
  await expect(page.getByRole("list", { name: de.models.listLabel })).not.toContainText(
    de.models.role.reranker,
  );
  await page.getByRole("button", { name: de.package.choose }).click();
  await expect(page.getByText("Übernommen: Schnell", { exact: true })).toBeVisible({
    timeout: 30_000,
  });
});

test("L26 language and colour scheme switch at once and are kept", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/settings");
  await page.getByRole("radio", { name: de.appearance.dark }).check();
  await expect(page.locator("html")).toHaveAttribute("data-color-scheme", "dark");
  await page.getByRole("radio", { name: "English" }).check();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(en.title);
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  await expect(page.getByRole("radio", { name: en.appearance.dark })).toBeChecked();
  await shot(page, "settings-english-dark");
  // Arrow keys move within a group.
  await page.getByRole("radio", { name: en.appearance.dark }).focus();
  await page.keyboard.press("ArrowLeft");
  await expect(page.getByRole("radio", { name: en.appearance.light })).toBeChecked();
  await expect(page.locator("html")).toHaveAttribute("data-color-scheme", "light");
  const stored = await page.evaluate(async () => {
    const mock = (globalThis as unknown as { __ragoxideMock: Mock }).__ragoxideMock;
    return mock.api.get_settings();
  });
  expect(stored).toMatchObject({ ui_language: "en", color_scheme: "light" });
});

test("L27 L28 „Erweitert“ and „Integrität prüfen“: only the changed file is read again", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/settings");
  await page.evaluate(async () => {
    const mock = (globalThis as unknown as { __ragoxideMock: Mock }).__ragoxideMock;
    await mock.whenIdle();
    mock.disk.modifyInPlace(String.raw`C:\Ablage\notizen.md`);
  });
  const toggle = page.getByRole("button", { name: de.advanced.toggle });
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  await toggle.click();
  await expect(page.getByRole("region", { name: de.advanced.levelsHeading })).toContainText(
    "nicht geladen (5,1 GB)",
  );
  await shot(page, "advanced");
  await page.getByRole("button", { name: de.integrity.start }).click();
  await expect(page.getByText("7 Dateien geprüft, 1 neu eingelesen.")).toBeVisible({
    timeout: 30_000,
  });
  await shot(page, "integrity-done");
});

for (const width of Object.keys(WIDTHS) as (keyof typeof WIDTHS)[]) {
  for (const scheme of ["light", "dark"] as const) {
    for (const language of ["de", "en"] as const) {
      test(`L36 L38 every state of the setup and the settings fits and has enough contrast (${width}, ${scheme}, ${language})`, async ({
        page,
      }) => {
        const text = language === "de" ? de : en;
        // Many states in one run, with a download in the mock's tempo: a generous upper bound.
        test.setTimeout(180_000);
        const tag = `${width}-${scheme}-${language}`;
        await page.emulateMedia({ colorScheme: scheme });
        await page.setViewportSize({ width: WIDTHS[width], height: 900 });
        // Step 1 below the minimum, step 2 with too little space.
        await page.goto(`/?mock-scenario=weak-machine&mock-lang=${language}`);
        await expect(page.getByRole("region", { name: text.computer.weakHeading })).toBeVisible();
        await checkState(page, `setup-weak-${tag}`);
        await page.goto(`/?mock-scenario=download-disk-full&mock-lang=${language}`);
        await page.getByRole("button", { name: text.computer.next }).click();
        await expect(page.getByRole("region", { name: text.models.spaceHeading })).toBeVisible();
        await checkState(page, `setup-models-${tag}`);
        // Downloading (held), then the question of an incomplete package.
        await holdAbove0(page);
        await page.locator("main .actions button.primary").last().click();
        const bar = page.getByRole("progressbar", { name: text.models.progressLabel });
        // Held at 1 % or more before going on, so the hold does not catch the resumed one.
        await expect
          .poll(async () => Number((await bar.getAttribute("aria-valuenow")) ?? 0))
          .toBeGreaterThan(0);
        await checkState(page, `setup-downloading-${tag}`);
        await page.getByRole("button", { name: text.models.pause }).click();
        await expect(page.getByRole("button", { name: text.models.resume })).toBeVisible();
        await page.evaluate(() => {
          const mock = (globalThis as unknown as { __ragoxideMock: Mock }).__ragoxideMock;
          const pick = mock.api.pick_folder;
          mock.api.pick_folder = (args) =>
            pick({ ...(args as object), start: String.raw`C:\Ablage` });
        });
        await page.getByRole("button", { name: text.package.choose }).click();
        await expect(
          page.getByRole("button", { name: text.package.downloadMissing }),
        ).toBeVisible();
        await checkState(page, `setup-paused-question-${tag}`);
        // A failed download with its details.
        await mockDo(page, "release");
        await page.getByRole("button", { name: text.models.resume }).click();
        const card = page.getByRole("region", { name: text.error.heading });
        await expect(card).toBeVisible({ timeout: 30_000 });
        await card.getByRole("button", { name: text.details }).click();
        await checkState(page, `setup-error-${tag}`);
        // The settings with "Erweitert" open and a finished check.
        await page.goto(`/?mock-lang=${language}#/settings`);
        await page.getByRole("button", { name: text.advanced.toggle }).click();
        await page.getByRole("button", { name: text.integrity.start }).click();
        await expect(page.getByText(/7 (Dateien geprüft|files checked)/)).toBeVisible({
          timeout: 30_000,
        });
        await checkState(page, `settings-${tag}`);
      });
    }
  }
}
