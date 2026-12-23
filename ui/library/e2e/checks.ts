// Checks shared by the browser tests of the library: every test fails on a console error,
// an unhandled rejection or a request to another origin (L30, L33); contrast, target
// sizes and fit of a state (L36, L38); screenshots with SCREENSHOT_DIR.
import { join } from "node:path";
import { expect, test as base, type Page } from "@playwright/test";

/**
 * Tab (Shift+Tab with `back`) through every control. WebKit on macOS, like Safari and
 * WKWebView, moves the focus with Tab only between fields and lists unless the system
 * setting "Keyboard navigation" is on; Option+Tab always reaches every control.
 */
export async function tab(page: Page, back = false): Promise<void> {
  const webkit = page.context().browser()?.browserType().name() === "webkit";
  await page.keyboard.press(`${webkit ? "Alt+" : ""}${back ? "Shift+" : ""}Tab`);
}

/** `test` with a guard around every test: no console error, no foreign request. */
export const test = base.extend<{ guard: string[] }>({
  guard: [
    async ({ page, baseURL }, use) => {
      const ORIGIN = baseURL!;
      const problems: string[] = [];
      // The browser asks for /favicon.ico by itself and the frame has none; that one 404
      // is no error of the page. Everything else counts, with its address.
      const favicon = (url: string) => url === `${ORIGIN}/favicon.ico`;
      page.on("console", (message) => {
        if (message.type() !== "error") return;
        const at = message.location().url;
        if (message.text().startsWith("Failed to load resource") && favicon(at)) return;
        problems.push(`console: ${message.text()} (${at})`);
      });
      page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
      page.on("request", (request) => {
        const url = request.url();
        if (!url.startsWith(ORIGIN) && !/^(data|blob):/.test(url)) problems.push(`request: ${url}`);
      });
      page.on("requestfailed", (request) => {
        problems.push(`request failed: ${request.url()} ${request.failure()?.errorText ?? ""}`);
      });
      page.on("response", (response) => {
        const status = response.status();
        if (status >= 400 && !(status === 404 && favicon(response.url()))) {
          problems.push(`response: ${status} ${response.url()}`);
        }
      });
      await use(problems);
      expect(problems).toEqual([]);
    },
    { auto: true },
  ],
});

export { expect };

/**
 * A screenshot of the whole page with SCREENSHOT_DIR. The main area scrolls by itself, so
 * for the picture the frame takes the height of its content and gets it back afterwards.
 */
export async function shot(page: Page, name: string): Promise<void> {
  const dir = process.env.SCREENSHOT_DIR;
  if (!dir) return;
  const grow = (on: boolean) =>
    page.evaluate((on) => {
      for (const selector of ["html", "body", "#app", ".frame", ".body", "main"]) {
        const element = document.querySelector<HTMLElement>(selector);
        if (!element) continue;
        element.style.height = on ? "auto" : "";
        element.style.overflow = on ? "visible" : "";
      }
    }, on);
  await grow(true);
  await page.screenshot({ path: join(dir, `library-${name}.png`), fullPage: true });
  await grow(false);
}

/**
 * What the tests use of the mock backend of the page (`window.__ragoxideMock`); browser
 * tests cannot import `$api`, so the shape is written out here.
 */
export interface Mock {
  api: Record<string, (args?: unknown) => Promise<unknown>>;
  disk: {
    addFile(path: string): void;
    setReachable(dir: string, reachable: boolean): void;
    modifyInPlace(path: string): void;
  };
  modelFiles: { hold(): void; release(): void; failChecksumOnce(key: string): void };
  whenIdle(): Promise<void>;
}

/**
 * Contrast of texts (4.5:1) and of lines of controls and bars (3:1) inside `root`, the
 * colours as the browser computes them.
 */
export async function contrastProblems(page: Page, root = "main"): Promise<string[]> {
  return page.evaluate((root) => {
    const canvas = document.createElement("canvas").getContext("2d", {
      willReadFrequently: true,
    })!;
    const rgba = (color: string) => {
      canvas.clearRect(0, 0, 1, 1);
      canvas.fillStyle = "rgba(0,0,0,0)";
      canvas.fillStyle = color;
      canvas.fillRect(0, 0, 1, 1);
      return [...canvas.getImageData(0, 0, 1, 1).data];
    };
    const luminance = ([r, g, b]: number[]) => {
      const [R, G, B] = [r, g, b].map((v) => {
        const c = v / 255;
        return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
      });
      return 0.2126 * R + 0.7152 * G + 0.0722 * B;
    };
    const ratio = (a: number[], b: number[]) => {
      const [x, y] = [luminance(a), luminance(b)];
      return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
    };
    const ground = (element: Element | null): number[] => {
      for (let node = element; node; node = node.parentElement) {
        const color = rgba(getComputedStyle(node).backgroundColor);
        if (color[3] > 0) return color;
      }
      return rgba(getComputedStyle(document.body).backgroundColor);
    };
    const problems: string[] = [];
    for (const element of document.querySelectorAll<HTMLElement>(`${root} *`)) {
      const style = getComputedStyle(element);
      const box = element.getBoundingClientRect();
      if (box.width <= 1 || box.height <= 1 || style.visibility === "hidden") continue;
      if ((element as HTMLButtonElement).disabled) continue;
      const text = [...element.childNodes].some(
        (n) => n.nodeType === Node.TEXT_NODE && n.textContent!.trim() !== "",
      );
      if (text) {
        const value = ratio(rgba(style.color), ground(element));
        if (value < 4.5) {
          problems.push(`text ${value.toFixed(2)} ${element.textContent!.trim().slice(0, 40)}`);
        }
      }
      const control = element.matches("button, input, [role=menuitem], [role=progressbar]");
      const border = parseFloat(style.borderTopWidth);
      const line = rgba(style.borderTopColor);
      if (control && border >= 1 && style.borderTopStyle !== "none" && line[3] > 0) {
        const behind = ground(element.parentElement);
        const own = rgba(style.backgroundColor);
        const value = Math.max(ratio(line, behind), own[3] > 0 ? ratio(own, behind) : 0);
        if (value < 3) {
          problems.push(`line ${value.toFixed(2)} ${element.textContent!.trim().slice(0, 40)}`);
        }
      }
      if (element.getAttribute("role") === "progressbar") {
        const fill = element.firstElementChild;
        if (fill) {
          const value = ratio(
            rgba(getComputedStyle(fill).backgroundColor),
            rgba(style.backgroundColor),
          );
          if (value < 3) problems.push(`bar ${value.toFixed(2)}`);
        }
      }
    }
    return problems;
  }, root);
}

/** Controls inside `root` smaller than 44 x 44 px; radios count by their label. */
export async function smallControls(page: Page, root = "main"): Promise<string[]> {
  return page.evaluate(
    (root) =>
      [...document.querySelectorAll<HTMLElement>(`${root} button, ${root} input, ${root} label`)]
        .filter((el) => !(el instanceof HTMLInputElement && el.type === "radio"))
        .filter((el) => el.getBoundingClientRect().width > 0)
        .filter((el) => {
          const box = el.getBoundingClientRect();
          return box.height < 43.5 || box.width < 43.5;
        })
        .map((el) => {
          const box = el.getBoundingClientRect();
          return `${el.textContent?.trim().slice(0, 30)} ${box.width}x${box.height}`;
        }),
    root,
  );
}

/** Nothing scrolls sideways (page, main area); menus and questions stay in the window. */
export async function fits(page: Page): Promise<{ page: number; main: number; outside: string[] }> {
  return page.evaluate(() => {
    const main = document.querySelector("main")!;
    const outside = [...document.querySelectorAll<HTMLElement>("[role=menu]")]
      .filter((el) => {
        const box = el.getBoundingClientRect();
        return box.left < 0 || box.right > innerWidth + 0.5 || box.top < 0;
      })
      .map((el) => el.textContent?.slice(0, 40) ?? "");
    return {
      page: document.documentElement.scrollWidth - innerWidth,
      main: main.scrollWidth - main.clientWidth,
      outside,
    };
  });
}

/** Asserts L36 and L38 for the state on display and takes its screenshot. */
export async function checkState(page: Page, name: string): Promise<void> {
  expect(await contrastProblems(page), name).toEqual([]);
  expect(await smallControls(page), name).toEqual([]);
  const fit = await fits(page);
  expect(fit.page, name).toBeLessThanOrEqual(0);
  expect(fit.main, name).toBeLessThanOrEqual(0);
  expect(fit.outside, name).toEqual([]);
  await shot(page, name);
}
