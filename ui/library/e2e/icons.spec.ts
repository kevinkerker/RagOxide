// The icons added to the shell (L49, ADR 0148, 0182) as the browser draws them: every new
// icon at 16 and 20 px, in light and dark, labelled with its name. The sheet is mounted
// into the running app with the app's own module instances (the URLs it loaded), so it
// is the real component, not a copy. SCREENSHOT_DIR=<folder> saves one picture per size
// and scheme for the review.
import { expect, shot, test } from "./checks";

const NEW = ["warning", "error", "pencil", "more", "up", "down", "arrow", "send", "stop", "folder"];

for (const scheme of ["light", "dark"] as const) {
  for (const size of [16, 20]) {
    test(`L49 the new icons at ${size} px in ${scheme}: visible, hidden from screen readers`, async ({
      page,
    }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await page.setViewportSize({ width: 900, height: 500 });
      await page.goto("/#/settings");
      await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
      // The URLs the app loaded Svelte and the icon from: the same module instances.
      const [svelteUrl, iconUrl] = await page.evaluate(() => {
        const loaded = performance.getEntriesByType("resource").map((e) => e.name);
        return [
          loaded.find((url) => url.includes("/.vite/deps/svelte.js"))!,
          loaded.find((url) => url.includes("/shell/Icon.svelte"))!,
        ];
      });
      await page.addScriptTag({
        type: "module",
        content: `import { mount } from ${JSON.stringify(svelteUrl)};
import Icon from ${JSON.stringify(iconUrl)};
window.iconSheet = { mount, Icon };`,
      });
      await page.waitForFunction(() => "iconSheet" in window);
      const drawn = await page.evaluate(
        async ([names, size]) => {
          const { mount, Icon } = (
            window as unknown as {
              iconSheet: { mount: (c: unknown, o: unknown) => unknown; Icon: unknown };
            }
          ).iconSheet;
          const sheet = document.createElement("div");
          sheet.id = "icon-sheet";
          sheet.style.cssText =
            "position:fixed;inset:0;z-index:100;display:grid;grid-template-columns:repeat(5,1fr);" +
            "gap:var(--space-4);padding:var(--space-6);background:var(--color-frame);" +
            "color:var(--color-text);font-family:var(--font-ui);font-size:var(--text-ui)";
          for (const name of names as string[]) {
            const cell = document.createElement("figure");
            cell.style.cssText =
              "margin:0;display:flex;flex-direction:column;align-items:center;gap:var(--space-2)";
            const box = document.createElement("span");
            box.dataset.icon = name;
            const label = document.createElement("figcaption");
            label.textContent = name;
            cell.append(box, label);
            sheet.append(cell);
            mount(Icon, { target: box, props: { name, size } });
          }
          document.body.append(sheet);
          await new Promise((resolve) => requestAnimationFrame(resolve));
          return (names as string[]).map((name) => {
            const svg = sheet.querySelector(`[data-icon="${name}"] svg`)!;
            const box = svg.getBoundingClientRect();
            return {
              name,
              hidden: svg.getAttribute("aria-hidden"),
              width: box.width,
              shapes: svg.querySelectorAll("path, rect, circle").length,
              filled: [...svg.querySelectorAll("rect, circle")].every(
                (s) => s.getAttribute("fill") === "currentColor",
              ),
            };
          });
        },
        [NEW, size] as const,
      );
      expect(drawn.map((d) => d.name)).toEqual(NEW);
      for (const icon of drawn) {
        expect(icon.hidden, icon.name).toBe("true");
        expect(icon.width, icon.name).toBe(size);
        expect(icon.shapes, icon.name).toBeGreaterThan(0);
        expect(icon.filled, icon.name).toBe(true);
      }
      expect(drawn.find((d) => d.name === "more")?.shapes).toBe(3);
      expect(drawn.find((d) => d.name === "stop")?.shapes).toBe(1);
      await shot(page, `icons-${size}px-${scheme}`);
    });
  }
}
