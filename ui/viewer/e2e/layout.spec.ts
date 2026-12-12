// Every reachable state of the view in the three layouts, with an evidence column of 320 and
// 900 px, light and dark, German and English (M55, M57): nothing cut off, no horizontal
// scrolling of page or evidence column, text contrast at least 4.5:1, controls at least
// 44 px. SCREENSHOT_DIR=<folder> saves a screenshot of every state.
import { join } from "node:path";
import { expect, type Page } from "@playwright/test";
import {
  answerWith,
  choose,
  excerptDrawn,
  fixture,
  fromMock,
  install,
  openAndAsk,
  type Citation,
  type Fixture,
  test,
} from "./fixtures";

const SCREENSHOT_DIR = process.env.SCREENSHOT_DIR;

const LAYOUTS = [
  { name: "wide-320", width: 1440, column: 320 },
  { name: "wide-900", width: 1440, column: 900 },
  { name: "medium", width: 960, column: null },
  { name: "narrow", width: 600, column: null },
] as const;

/** Text contrast and control sizes inside the view; the worst values and offenders. */
async function measure(page: Page) {
  return page.locator("#evidence section.viewer").evaluate((root) => {
    const parse = (color: string) => {
      const m = /rgba?\(([^)]+)\)/.exec(color);
      if (!m) return null;
      const [r, g, b, a = 1] = m[1]
        .split(/[ ,/]+/)
        .filter(Boolean)
        .map(Number);
      return { r, g, b, a };
    };
    const lum = ({ r, g, b }: { r: number; g: number; b: number }) => {
      const c = [r, g, b].map((v) => {
        const s = v / 255;
        return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
      });
      return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    };
    const background = (el: Element | null) => {
      for (let node = el; node; node = node.parentElement) {
        const c = parse(getComputedStyle(node).backgroundColor);
        if (c && c.a > 0.5) return c;
      }
      return { r: 255, g: 255, b: 255, a: 1 };
    };
    const ratio = (a: number, b: number) => (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
    const low: string[] = [];
    let worst = 21;
    for (const el of root.querySelectorAll<HTMLElement>("*")) {
      const own = [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent!.trim() !== "");
      if (!own || el.closest(".sr-only") || el.offsetParent === null) continue;
      const fg = parse(getComputedStyle(el).color);
      if (!fg) continue;
      const r = ratio(lum(fg), lum(background(el)));
      worst = Math.min(worst, r);
      if (r < 4.5)
        low.push(
          `${el.tagName.toLowerCase()}.${el.className}: ${r.toFixed(2)} "${el.textContent!.trim().slice(0, 30)}"`,
        );
    }
    // Lines of controls, the ink frame of the marks, dashed marks and margin numbers: at
    // least 3:1 against what lies behind them (M55); a filled number counts by its fill.
    const lines: string[] = [];
    let worstLine = 21;
    const behind = (el: Element) => background(el.parentElement);
    for (const el of root.querySelectorAll<HTMLElement>(
      "button, select, input, [role=button], mark.area, span.area, .number",
    )) {
      if (el.offsetParent === null) continue;
      const style = getComputedStyle(el);
      const back = lum(behind(el));
      const candidates: number[] = [];
      const border = parse(style.borderTopColor);
      if (style.borderTopStyle !== "none" && parseFloat(style.borderTopWidth) > 0 && border) {
        candidates.push(ratio(lum(border), back));
      }
      const fill = parse(style.backgroundColor);
      if (fill && fill.a > 0.5) candidates.push(ratio(lum(fill), back));
      if (candidates.length === 0) continue;
      const best = Math.max(...candidates);
      worstLine = Math.min(worstLine, best);
      if (best < 3) {
        lines.push(
          `${el.tagName.toLowerCase()}.${el.className}: ${best.toFixed(2)} "${(el.getAttribute("aria-label") ?? el.textContent ?? "").trim().slice(0, 30)}"`,
        );
      }
    }
    const small: string[] = [];
    for (const el of root.querySelectorAll<HTMLElement>("button, select, input, [role=button]")) {
      if (el.offsetParent === null) continue;
      const box = el.getBoundingClientRect();
      if (box.width < 44 - 0.5 || box.height < 44 - 0.5) {
        small.push(
          `${el.tagName.toLowerCase()} "${(el.getAttribute("aria-label") ?? el.textContent ?? "").trim().slice(0, 30)}" ${Math.round(box.width)}×${Math.round(box.height)}`,
        );
      }
    }
    return { worst, low, small, lines, worstLine };
  });
}

async function overflow(page: Page) {
  return page.evaluate(() => {
    const doc = document.documentElement;
    const evidence = document.getElementById("evidence")!;
    return {
      page: doc.scrollWidth - doc.clientWidth,
      evidence: evidence.scrollWidth - evidence.clientWidth,
    };
  });
}

for (const scheme of ["light", "dark"] as const) {
  for (const lang of ["de", "en"] as const) {
    for (const layout of LAYOUTS) {
      test(`states in ${layout.name}, ${scheme}, ${lang} (M55, M57)`, async ({ page }) => {
        test.setTimeout(120_000);
        await page.setViewportSize({ width: layout.width, height: 900 });
        if (layout.column) {
          await page.addInitScript((width) => {
            localStorage.setItem("ragoxide.evidence-column", JSON.stringify({ width, open: true }));
          }, layout.column);
        }
        const amtsblatt = fixture("de-eu-amtsblatt-l-141-2013.pdf");
        const berlin = fixture("de-gvbl-berlin-1954-s0293.jpg");
        const destatis = fixture("de-destatis-grunddaten-krankenhaeuser-2120611257005.xlsx");
        await install(page, [amtsblatt, berlin, destatis]);
        await page.goto(
          `/?mock-scenario=stale-sources,folder-unreachable&mock-lang=${lang}&mock-color-scheme=${scheme}`,
        );
        const pick = (f: Fixture, i: number): Citation => ({
          fixture: f,
          anchors: f.content!.elements[i].anchors,
          text: f.content!.elements[i].text,
        });
        const citations: [string, Citation][] = [
          ["pdf", pick(amtsblatt, 39)],
          ["scan", pick(berlin, 5)],
          ["sheet", pick(destatis, 6)],
          ["text", await fromMock(page, "onboarding.docx", [2, 4])],
          ["slides", await fromMock(page, "schulung.pptx", [5], true)],
          ["stale", await fromMock(page, "pruefordnung.pdf", [2])],
          ["unreachable", await fromMock(page, "\\\\nas\\archiv", [0])],
        ];
        // notizen.md is gone in this scenario: cite it with an anchor of its own.
        const removed = await fromMock(page, "onboarding.docx", [1]);
        citations.push([
          "removed",
          {
            ...removed,
            fixture: {
              ...removed.fixture,
              id: "doc-notizen",
              record: {
                ...removed.fixture.record,
                id: "doc-notizen",
                path: "C:\\Ablage\\notizen.md",
              },
            },
          },
        ]);
        await answerWith(
          page,
          citations.map(([, c]) => c),
        );
        await openAndAsk(page, "viewer: Zustände", null);
        const label = lang === "de" ? "Quelle {number}" : "Source {number}";
        const results: Record<string, unknown> = {};
        const check = async (state: string) => {
          const over = await overflow(page);
          const measured = await measure(page);
          results[state] = {
            over,
            worst: measured.worst.toFixed(2),
            lines: measured.worstLine.toFixed(2),
          };
          expect.soft(over.page, `${state}: page scrolls sideways`).toBeLessThanOrEqual(0);
          expect.soft(over.evidence, `${state}: evidence scrolls sideways`).toBeLessThanOrEqual(0);
          expect.soft(measured.low, `${state}: contrast`).toEqual([]);
          expect.soft(measured.lines, `${state}: lines`).toEqual([]);
          expect.soft(measured.small, `${state}: control size`).toEqual([]);
          if (SCREENSHOT_DIR) {
            const path = join(SCREENSHOT_DIR, `m57-${layout.name}-${scheme}-${lang}-${state}.png`);
            // Narrow: answer and evidence scroll as one page; the view as the window shows it.
            if (layout.name === "narrow") {
              await page.locator("#evidence section.viewer").evaluate((v) => v.scrollIntoView());
              await page.screenshot({ path });
            } else {
              await page.locator("#evidence").screenshot({ path });
            }
          }
        };
        for (const [n, [state]] of citations.entries()) {
          await choose(page, n + 1, label);
          if (state === "pdf" || state === "scan" || state === "stale") await excerptDrawn(page);
          else await page.locator("#evidence section.viewer").waitFor();
          await page
            .locator("#evidence section.viewer")
            .evaluate(() => new Promise(requestAnimationFrame));
          await check(state);
          if (state === "pdf") {
            await page
              .locator("#evidence")
              .getByRole("button", { name: lang === "de" ? "Ganze Seite" : "Whole page" })
              .click();
            await page
              .locator("#evidence [data-whole-page] canvas")
              .first()
              .waitFor({ state: "attached" });
            await check("whole-page");
            await page
              .locator("#evidence")
              .getByRole("button", { name: lang === "de" ? "Ausschnitt" : "Excerpt" })
              .click();
          }
        }
        console.log(`M57 ${layout.name} ${scheme} ${lang}: ${JSON.stringify(results)}`);
      });
    }
  }
}
