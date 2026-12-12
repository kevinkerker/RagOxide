// The jump to the passage measured in the browser (M11, F-M23): the first excerpt, or for an
// outdated source the frame "veraltet", stands at the top of the view's scroll box (within
// 2 px), also after further render steps, after the page map moved beside the excerpts,
// after the window changed its width and after a change of size alone. Scrolling, pointing,
// a key, a scroll from outside and a new target end the hold.
import { expect, type Page } from "@playwright/test";
import { choose, excerptDrawn, openChat, test, watch } from "./fixtures";

/** Distance of the jump target to the top of the view's scroll box, and the room to scroll. */
async function place(page: Page) {
  return page.locator("#evidence [data-scroll-root]").evaluate((root) => {
    const target = root.querySelector("[data-jump]")!;
    return {
      offset: target.getBoundingClientRect().top - root.getBoundingClientRect().top,
      top: root.scrollTop,
      room: root.scrollHeight - root.clientHeight,
      tag: `${target.tagName.toLowerCase()}.${target.className.split(" ")[0]}`,
    };
  });
}

/** Two frames: the layout of the next render step has happened. */
async function frames(page: Page) {
  await page.evaluate(
    () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
  );
}

/**
 * Grows the nearest element above the jump target by 120 px: a change of size only, no new
 * nodes, so only the observer of sizes can see it (H8). Returns the grown element.
 */
async function grow(page: Page): Promise<string> {
  return page.locator("#evidence [data-scroll-root]").evaluate((root) => {
    const target = root.querySelector("[data-jump]")!;
    const top = target.getBoundingClientRect().top;
    for (let node: Element = target; node !== root; node = node.parentElement!) {
      let above = node.previousElementSibling as HTMLElement | null;
      while (above && above.getBoundingClientRect().bottom > top + 1) {
        above = above.previousElementSibling as HTMLElement | null;
      }
      if (above) {
        above.style.minHeight = `${above.getBoundingClientRect().height + 120}px`;
        return `${above.tagName.toLowerCase()}.${above.className.split(" ")[0]}`;
      }
    }
    throw new Error("nothing above the jump target");
  });
}

/** Init script: counts the live observers of node changes on the view's scroll box. */
function countHolds() {
  const live = new Set<MutationObserver>();
  const observe = MutationObserver.prototype.observe;
  const disconnect = MutationObserver.prototype.disconnect;
  MutationObserver.prototype.observe = function (target, options) {
    if (target instanceof Element && target.hasAttribute("data-scroll-root")) live.add(this);
    return observe.call(this, target, options);
  };
  MutationObserver.prototype.disconnect = function () {
    live.delete(this);
    return disconnect.call(this);
  };
  (globalThis as unknown as { __holds: () => number }).__holds = () => live.size;
}

/** Opens the chat example and its first source at 1440 px; the passage stands at the top. */
async function opened(page: Page) {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/");
  await openChat(page, "Wie oft wird ein Gerät geprüft?");
  await choose(page, 1);
  await excerptDrawn(page);
  await expect(page.locator("#evidence .paged.side")).toBeAttached();
  await expect.poll(async () => Math.abs((await place(page)).offset)).toBeLessThanOrEqual(2);
  await frames(page);
}

/** After the hold ended: a change of size above the target leaves the box where it is. */
async function notHeld(page: Page) {
  const before = (await place(page)).offset;
  await grow(page);
  await frames(page);
  await frames(page);
  expect((await place(page)).offset).toBeGreaterThan(before + 100);
}

/** The target stands at the top and stays there through further steps. */
async function standsAtTop(page: Page, tag: string) {
  await expect.poll(async () => Math.abs((await place(page)).offset)).toBeLessThanOrEqual(2);
  const first = await place(page);
  expect(first.tag).toBe(tag);
  // The box really scrolled: the target was below the top before.
  expect(first.top).toBeGreaterThan(0);
  await frames(page);
  expect(Math.abs((await place(page)).offset)).toBeLessThanOrEqual(2);
  // A layout change after the jump (narrower window, still wide layout).
  await page.setViewportSize({ width: 1300, height: 900 });
  await frames(page);
  await expect.poll(async () => Math.abs((await place(page)).offset)).toBeLessThanOrEqual(2);
  await frames(page);
  const last = await place(page);
  expect(Math.abs(last.offset)).toBeLessThanOrEqual(2);
  return { first, last };
}

/** A change of size only (no new nodes) above the target: the hold aligns it again (H8). */
async function heldThroughSize(page: Page) {
  const grown = await grow(page);
  await expect.poll(async () => Math.abs((await place(page)).offset)).toBeLessThanOrEqual(2);
  await frames(page);
  expect(Math.abs((await place(page)).offset)).toBeLessThanOrEqual(2);
  return grown;
}

test("jump: the first excerpt stands at the top of the view, also after the map moved beside it (M11)", async ({
  page,
}) => {
  const problems = watch(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/");
  await openChat(page, "Wie oft wird ein Gerät geprüft?");
  await choose(page, 1);
  await excerptDrawn(page);
  await expect(page.locator("#evidence .paged.side")).toBeAttached();
  const result = await standsAtTop(page, "figure.excerpt");
  const grown = await heldThroughSize(page);
  console.log(`M11 normal: ${JSON.stringify({ ...result, grown })}`);
  await expect(page.locator("#evidence figure.excerpt mark").first()).toBeInViewport();
  expect(problems).toEqual([]);
});

test("jump of an outdated source: the frame veraltet with the quote stands at the top (M11, F-M23)", async ({
  page,
}) => {
  const problems = watch(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?mock-scenario=stale-sources");
  await openChat(page, "Was steht in den Notizen zur Prüfung?");
  await choose(page, 1);
  await excerptDrawn(page);
  await expect(page.locator("#evidence .paged.side")).toBeAttached();
  const result = await standsAtTop(page, "section.stale");
  console.log(`M11 stale: ${JSON.stringify(result)}`);
  const evidence = page.locator("#evidence");
  await expect(evidence.getByRole("heading", { name: "veraltet" })).toBeInViewport();
  await expect(evidence.getByRole("heading", { name: "Zitiert bei der Antwort" })).toBeInViewport();
  expect(problems).toEqual([]);
});

test("jump: scrolling by the user ends holding the passage (M11)", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/");
  await openChat(page, "Wie oft wird ein Gerät geprüft?");
  await choose(page, 1);
  await excerptDrawn(page);
  await expect.poll(async () => Math.abs((await place(page)).offset)).toBeLessThanOrEqual(2);
  const root = page.locator("#evidence [data-scroll-root]");
  await root.hover();
  await page.mouse.wheel(0, -200);
  await expect.poll(async () => (await place(page)).offset).toBeGreaterThan(50);
  await page.setViewportSize({ width: 1300, height: 900 });
  await frames(page);
  await frames(page);
  expect((await place(page)).offset).toBeGreaterThan(50);
});

test("jump: a scroll from outside (screen reader, search, Tab) ends holding the passage (M11)", async ({
  page,
}) => {
  await opened(page);
  await page.locator("#evidence [data-scroll-root]").evaluate((root) => (root.scrollTop -= 40));
  await expect.poll(async () => (await place(page)).offset).toBeGreaterThan(30);
  await notHeld(page);
});

test("jump: pointing into the box ends holding the passage (M11)", async ({ page }) => {
  await opened(page);
  const picture = page.locator("#evidence figure.excerpt .picture").first();
  const box = (await picture.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.up();
  await notHeld(page);
});

test("jump: a key in the box ends holding the passage (M11)", async ({ page }) => {
  await opened(page);
  await page
    .locator("#evidence [data-scroll-root] button")
    .first()
    .evaluate((button) => (button as HTMLElement).focus({ preventScroll: true }));
  await page.keyboard.press("Shift");
  await notHeld(page);
});

test("jump: a new target ends the hold of the old one; 12 switches leave one (M11)", async ({
  page,
}) => {
  await page.addInitScript(countHolds);
  await opened(page);
  for (let i = 0; i < 12; i++) {
    await choose(page, i % 2 === 0 ? 2 : 1);
    await excerptDrawn(page);
  }
  await frames(page);
  const holds = () =>
    page.evaluate(() => (globalThis as unknown as { __holds: () => number }).__holds());
  await expect.poll(holds).toBe(1);
});
