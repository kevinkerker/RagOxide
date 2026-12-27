// The library in the browser against the mock backend (Edge, ADR 0114; L41): registering,
// excluding with "Rückgängig", including again, deregistering with the question, the
// unreachable folder, "Erneut versuchen", the keyboard (L34), a large library (L13), and
// every state in three widths, light and dark, German and English (L36, L38). Every test
// fails on a console error or a request to another origin (checks.ts, L30, L33).
// SCREENSHOT_DIR=<folder> saves screenshots of every state.
import type { Page } from "@playwright/test";
import de from "../i18n/de.json" with { type: "json" };
import en from "../i18n/en.json" with { type: "json" };
import { checkState, expect, shot, tab, test, type Mock } from "./checks";

const PROJECTS = String.raw`C:\Users\Beispiel\Dokumente\Projekte`;
const NAS = String.raw`\\nas\Archiv`;
const WIDTHS = { wide: 1440, medium: 960, narrow: 560 } as const;

const folderCard = (page: Page, path: string) => page.getByRole("article", { name: path });

async function open(page: Page, query = "") {
  await page.goto(`/${query}#/library`);
  await expect(page.getByRole("heading", { level: 2, name: /Dokumente|Documents/ })).toBeVisible();
}

async function openGroups(page: Page) {
  const closed = page.locator("main .group .toggle[aria-expanded='false']");
  while ((await closed.count()) > 0) await closed.first().click();
}

async function idle(page: Page) {
  await page.evaluate(() =>
    (globalThis as unknown as { __ragoxideMock: Mock }).__ragoxideMock.whenIdle(),
  );
}

test("L04 L05 L07 L09 L14 register, exclude a file and a subfolder with undo, include again, deregister", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  await shot(page, "start");
  // Register through the dialog; the folder is read with a bar, then up to date.
  await page.getByRole("button", { name: de.addFolder }).click();
  const projects = folderCard(page, PROJECTS);
  await expect(projects).toBeVisible();
  await idle(page);
  await expect(projects).toContainText("5 Dokumente");
  await expect(projects).toContainText(de.folders.available);
  await expect(page.getByRole("region", { name: "Fehlgeschlagen (1)" })).toContainText(
    "defekt.pdf",
  );
  // Exclude a file: at once, the row goes, "Rückgängig" with the focus.
  await openGroups(page);
  await page.getByRole("button", { name: "Aktionen für Messwerte.xlsx" }).click();
  await page.getByRole("menuitem", { name: de.list.excludeFile }).click();
  await expect(page.getByRole("button", { name: "Messwerte.xlsx", exact: true })).toHaveCount(0);
  const undo = page
    .locator("main")
    .getByRole("group", { name: de.undo.label })
    .getByRole("button", { name: de.undo.button });
  await expect(undo).toBeFocused();
  await shot(page, "undo-file");
  await undo.click();
  await expect(page.locator("main").getByRole("group", { name: de.undo.label })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Messwerte.xlsx", exact: true })).toBeVisible();
  // The file is read again. When that begins and ends, everything below the folders moves,
  // and a click on a heading at that moment misses it.
  await idle(page);
  await expect(projects).toContainText("5 Dokumente");
  await expect(projects).toContainText(de.folders.available);
  // Exclude the subfolder: the number of documents in the line.
  await page.getByRole("button", { name: "Aktionen für Protokoll April.docx" }).click();
  await page
    .getByRole("menuitem", { name: "Unterordner „Protokolle“ ausschließen (2 Dokumente)" })
    .click();
  await expect(page.locator("main").getByRole("group", { name: de.undo.label })).toContainText(
    "Unterordner „Protokolle“ ausgeschlossen, 2 Dokumente.",
  );
  await expect(page.getByText("Protokoll April.docx")).toHaveCount(0);
  // Include it again from "Ausgeschlossen".
  const excluded = page.getByRole("region", { name: "Ausgeschlossen (1)" });
  const heading = excluded.getByRole("button", { name: "Ausgeschlossen (1)" });
  await heading.click();
  await expect(heading).toHaveAttribute("aria-expanded", "true");
  await expect(excluded).toContainText(`${PROJECTS}\\Protokolle`);
  await shot(page, "excluded");
  await excluded.getByRole("button", { name: de.excluded.include }).click();
  await expect(page.getByRole("region", { name: "Ausgeschlossen (0)" })).toBeVisible();
  await idle(page);
  await expect(projects).toContainText("5 Dokumente");
  // Deregister: the question in the card, the safe choice focused; then really.
  await projects.getByRole("button", { name: de.folders.remove }).click();
  await expect(projects).toContainText("5 Dokumente verschwinden aus der Bibliothek");
  await expect(projects.getByRole("button", { name: de.folders.keep })).toBeFocused();
  await shot(page, "remove-question");
  await page.keyboard.press("Escape");
  await expect(projects.getByRole("button", { name: de.folders.keep })).toHaveCount(0);
  await projects.getByRole("button", { name: de.folders.remove }).click();
  await projects.getByRole("button", { name: de.folders.remove }).last().click();
  await expect(folderCard(page, PROJECTS)).toHaveCount(0);
  await expect(page.getByText("Handbuch Kühlzelle.pdf")).toHaveCount(0);
  await expect(page.getByRole("button", { name: de.addFolder })).toBeFocused();
});

test("L06 an unreachable folder: warning card, „Erneut prüfen“ makes it available without reloading", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page, "?mock-scenario=folder-unreachable");
  const nas = folderCard(page, NAS);
  await expect(nas).toContainText(
    "Seine 5 Dokumente bleiben durchsuchbar. Die App prüft jede Minute, ob er wieder da ist.",
  );
  await nas.getByRole("button", { name: de.details }).click();
  await expect(nas).toContainText("the network path was not found");
  await shot(page, "unreachable");
  await page.evaluate((path) => {
    const mock = (globalThis as unknown as { __ragoxideMock: Mock }).__ragoxideMock;
    mock.disk.setReachable(path, true);
  }, NAS);
  await nas.getByRole("button", { name: de.folders.check }).click();
  await expect(nas).toContainText(de.folders.available);
  await expect(nas.getByRole("button", { name: de.folders.check })).toHaveCount(0);
});

test("L08 „Erneut versuchen“ tries every failed file again; the list stays current", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const syncs: string[] = [];
  await open(page, "?mock-scenario=ingest-error");
  await page.evaluate(() => {
    const mock = (globalThis as unknown as { __ragoxideMock: Mock }).__ragoxideMock;
    const sync = mock.api.sync;
    (window as unknown as { syncs: string[] }).syncs = [];
    mock.api.sync = (args) => {
      (window as unknown as { syncs: string[] }).syncs.push((args as { mode: string }).mode);
      return sync(args);
    };
  });
  const failed = page.getByRole("region", { name: "Fehlgeschlagen (1)" });
  await expect(failed).toContainText(de.fileError.parse);
  await shot(page, "failed");
  await failed.getByRole("button", { name: de.failed.retry }).dblclick();
  await expect(failed.getByRole("button", { name: de.failed.retry })).toBeEnabled();
  syncs.push(...(await page.evaluate(() => (window as unknown as { syncs: string[] }).syncs)));
  expect(syncs).toEqual(["retry_failed"]);
  await expect(page.getByRole("region", { name: "Fehlgeschlagen (1)" })).toContainText(
    "defekt.pdf",
  );
});

test("L34 keyboard: reading order (narrow: state before list), row menu with Enter and Space, Escape back", async ({
  page,
}) => {
  await page.setViewportSize({ width: 560, height: 1100 });
  await open(page);
  const order = await page.evaluate(() => {
    const state = document.querySelector("main .state")!;
    const list = document.querySelector("main .list")!;
    return {
      domFirst: state.compareDocumentPosition(list) & Node.DOCUMENT_POSITION_FOLLOWING,
      stateTop: state.getBoundingClientRect().top,
      listTop: list.getBoundingClientRect().top,
    };
  });
  expect(order.domFirst).toBeTruthy();
  expect(order.stateTop).toBeLessThan(order.listTop);
  // Group open with Enter, menu with Enter, arrows, Escape back to the button.
  const group = page.locator("main .group .toggle").first();
  await group.focus();
  await page.keyboard.press("Enter");
  await expect(group).toHaveAttribute("aria-expanded", "true");
  const more = page.getByRole("button", { name: "Aktionen für notizen.md" });
  await more.focus();
  await page.keyboard.press("Enter");
  const items = page.getByRole("menu").getByRole("menuitem");
  await expect(items.first()).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(items.nth(1)).toBeFocused();
  // The focus ring of the shell is visible.
  const outline = await items
    .nth(1)
    .evaluate((el) => [getComputedStyle(el).outlineStyle, getComputedStyle(el).outlineWidth]);
  expect(outline).toEqual(["solid", "2px"]);
  await shot(page, "menu-keyboard");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toHaveCount(0);
  await expect(more).toBeFocused();
  await page.keyboard.press(" ");
  await expect(items.first()).toBeFocused();
  // Exclude with the keyboard: the focus goes to "Rückgängig", never to the body.
  await page.keyboard.press("End");
  await expect(page.getByRole("menuitem", { name: de.list.excludeFile })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(
    page
      .locator("main")
      .getByRole("group", { name: de.undo.label })
      .getByRole("button", { name: de.undo.button }),
  ).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { level: 2, name: de.list.heading })).toBeFocused();
  // The search field and the filters with the keyboard.
  await tab(page);
  await expect(page.getByRole("searchbox", { name: de.list.search })).toBeFocused();
  await page.keyboard.type("budget");
  await expect(page.getByRole("button", { name: "budget.xlsx", exact: true })).toBeVisible();
  await tab(page);
  await tab(page);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: /^Eingelesen/ })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  // Collapsing a section with the keyboard.
  const folders = page.getByRole("button", { name: de.folders.heading, exact: true });
  await folders.focus();
  await page.keyboard.press("Enter");
  await expect(folders).toHaveAttribute("aria-expanded", "false");
});

test("L13 a library of 10,000 documents in 200 subfolders: filter and search answer within 500 ms", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/settings");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  // The records sync would bring for 10,000 files (the mock's ingestion takes 160 ms per
  // file in the browser, so the list comes from a stub with the same records).
  await page.evaluate(() => {
    const mock = (globalThis as unknown as { __ragoxideMock: Mock }).__ragoxideMock;
    const records: unknown[] = [];
    for (let i = 0; i < 10_000; i++) {
      const folder = `Ordner ${String(i % 200).padStart(3, "0")}`;
      const failed = i % 997 === 0;
      records.push({
        id: `doc-${i}`,
        path: `C:\\Ablage\\${folder}\\Datei ${String(i).padStart(5, "0")}.pdf`,
        format: "pdf",
        title: null,
        content_hash: failed ? null : `hash-${i}`,
        size_bytes: 1000,
        modified_at: 1,
        status: failed
          ? { type: "failed", kind: "parse", message: "parser error" }
          : { type: "indexed", chunks: 2 },
      });
    }
    mock.api.list_documents = async () => structuredClone(records);
  });
  await page.goto("/#/library");
  await expect(page.getByRole("button", { name: /^Alle 10000$/ })).toBeVisible({ timeout: 30_000 });
  const measure = (action: string, value: string) =>
    page.evaluate(
      async ([action, value]) => {
        const start = performance.now();
        if (action === "search") {
          const input = document.querySelector<HTMLInputElement>("main input[type=search]")!;
          input.value = value;
          input.dispatchEvent(new Event("input", { bubbles: true }));
        } else {
          [...document.querySelectorAll<HTMLButtonElement>("main .filters button")]
            .find((b) => b.textContent!.startsWith(value))!
            .click();
        }
        // After Svelte's update, layout and the next frame.
        await new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve, 0)));
        return performance.now() - start;
      },
      [action, value] as const,
    );
  const results: Record<string, number> = {};
  for (const [name, action, value] of [
    ["search one file", "search", "datei 04711"],
    ["search one subfolder (50 hits)", "search", "ordner 042\\"],
    ["search everything (10,000 hits)", "search", "datei"],
    ["search without hits", "search", "nichts"],
    ["clear the search", "search", ""],
    ["filter errors", "filter", "Fehler"],
    ["filter read", "filter", "Eingelesen"],
    ["filter all", "filter", "Alle"],
  ] as const) {
    results[name] = Math.round(await measure(action, value));
  }
  console.log(`L13 timings in ms: ${JSON.stringify(results)}`);
  await test.info().attach("L13 timings", { body: JSON.stringify(results, null, 2) });
  for (const [name, ms] of Object.entries(results)) expect(ms, name).toBeLessThanOrEqual(500);
  await shot(page, "large-library");
});

for (const width of Object.keys(WIDTHS) as (keyof typeof WIDTHS)[]) {
  for (const scheme of ["light", "dark"] as const) {
    for (const language of ["de", "en"] as const) {
      test(`L36 L38 every state of the library fits and has enough contrast (${width}, ${scheme}, ${language})`, async ({
        page,
      }) => {
        const text = language === "de" ? de : en;
        // Many states in one run, with a download in the mock's tempo: a generous upper bound.
        test.setTimeout(180_000);
        const tag = `${width}-${scheme}-${language}`;
        await page.emulateMedia({ colorScheme: scheme });
        await page.setViewportSize({ width: WIDTHS[width], height: 900 });
        await open(page, `?mock-scenario=folder-unreachable,ingest-error&mock-lang=${language}`);
        // Long names: 255 characters without a space, a path over 260 characters, a folder
        // with umlauts in NFD, a long UNC path as a watched folder.
        await page.evaluate(async () => {
          const mock = (globalThis as unknown as { __ragoxideMock: Mock }).__ragoxideMock;
          const long = `${"Pruefbericht_".repeat(19)}Ende.pdf`.slice(0, 251) + ".pdf";
          mock.disk.addFile(`C:\\Ablage\\${long}`);
          const deep = Array.from({ length: 12 }, (_, i) => `Unterordner-Ebene-${i + 1}`).join(
            "\\",
          );
          mock.disk.addFile(`C:\\Ablage\\${deep}\\Wartungsvertrag Kälteanlage.docx`);
          mock.disk.addFile(`C:\\Ablage\\U\u0308bergabe Ma\u0308rz\\Protokoll.md`);
          const unc = String.raw`\\server-mit-langem-namen-fuer-die-pruefung\freigabe-mit-langem-namen\Abteilung Qualitätssicherung\Unterlagen`;
          const folder = (await mock.api.pick_folder({ purpose: "watch", start: unc })) as string;
          await mock.api.add_folder({ path: folder });
          await mock.whenIdle();
          await mock.api.sync({ op: "long-names", mode: "normal" });
        });
        await expect(page.getByText(/Unterordner-Ebene-12|Wartungsvertrag/).first()).toBeAttached();
        await openGroups(page);
        await checkState(page, `overview-${tag}`);
        // The question when deregistering an unreachable folder.
        const nas = folderCard(page, NAS);
        await nas.getByRole("button", { name: text.folders.remove }).click();
        await checkState(page, `remove-question-${tag}`);
        await nas.getByRole("button", { name: text.folders.keep }).click();
        // The row menu of the longest name, then "Rückgängig".
        await page.locator("main .row .more").first().click();
        await expect(page.getByRole("menu")).toBeVisible();
        await checkState(page, `menu-${tag}`);
        await page.getByRole("menuitem", { name: text.list.excludeFile }).click();
        await expect(
          page.locator("main").getByRole("group", { name: text.undo.label }),
        ).toBeVisible();
        await checkState(page, `undo-${tag}`);
        // Exclusions open, details open, a search without hits.
        const excludedToggle = page.locator("main .panel .toggle").last();
        await excludedToggle.click();
        for (const details of await page.locator("main .details .toggle").all()) {
          if ((await details.getAttribute("aria-expanded")) === "false") await details.click();
        }
        await page.getByRole("searchbox").fill("gibt es nicht");
        await expect(page.getByText(text.list.noHits)).toBeVisible();
        await checkState(page, `details-search-${tag}`);
        // The empty library.
        await page.evaluate(async () => {
          const mock = (globalThis as unknown as { __ragoxideMock: Mock }).__ragoxideMock;
          const scope = (await mock.api.get_scope()) as { folders: { path: string }[] };
          for (const folder of scope.folders) await mock.api.remove_folder({ path: folder.path });
          await mock.whenIdle();
        });
        await expect(
          page.getByRole("heading", { level: 2, name: text.empty.heading }),
        ).toBeVisible();
        await checkState(page, `empty-${tag}`);
      });
    }
  }
}
