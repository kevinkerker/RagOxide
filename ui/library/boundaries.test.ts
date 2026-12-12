// Checks of the code of the library by search: imports only through $api and $shell (L02),
// only the commands and events of package L (L03), nothing inserted as HTML (L32), only
// tokens for colours, fonts and sizes (L37, L54), no display texts in the code (L39), and
// no user or temp paths, UTF-8 without BOM, LF (L47).
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";

const AREA = "library";
const DIR = join(process.cwd(), AREA);

function files(dir = DIR): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? files(path) : [path];
  });
}

/** The area's own code, without tests and their helpers. */
const sources = () =>
  files()
    .filter((f) => /\.(svelte|ts)$/.test(f) && !/\.(test|spec)\.ts$/.test(f) && !/testkit/.test(f))
    .map((path) => ({ path, text: readFileSync(path, "utf8") }));

const withoutComments = (text: string) =>
  text
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/(^|[^:"'`\\])\/\/.*$/gm, "$1");

const styles = (text: string) =>
  [...text.matchAll(/<style>([\s\S]*?)<\/style>/g)].map((m) => withoutComments(m[1])).join("\n");

test("L02 L50 shared code only through $api and $shell, nothing from another area", () => {
  for (const path of files().filter((f) => /\.(svelte|ts)$/.test(f))) {
    const text = withoutComments(readFileSync(path, "utf8"));
    const specifiers =
      /^\s*(?:import|export)\b[^;]*?\bfrom\s*["']([^"']+)["']|\bimport\s*\(\s*["']([^"']+)["']/gm;
    for (const [, staticFrom, dynamicFrom] of text.matchAll(specifiers)) {
      const from = staticFrom ?? dynamicFrom;
      const allowed =
        from === "$api" ||
        from === "$shell" ||
        from.startsWith("./") ||
        /^(svelte|vitest|@testing-library\/svelte|@playwright\/test$|node:)/.test(from) ||
        // Browser tests in e2e/ read the area's own texts.
        /^\.\.\/i18n\/(de|en)\.json$/.test(from);
      expect(allowed, `${path}: ${from}`).toBe(true);
    }
  }
});

test("L03 only the commands and events of package L; nothing about models", () => {
  const commands = new Set([
    "get_scope",
    "pick_folder",
    "add_folder",
    "remove_folder",
    "exclude",
    "include",
    "sync",
    "list_documents",
    "open_document",
    "reveal_document",
  ]);
  const events = new Set(["ingest_progress", "scope_changed", "settings_changed"]);
  const used = new Set<string>();
  const subscribed = new Set<string>();
  for (const { path, text } of sources()) {
    const code = withoutComments(text);
    for (const [, command] of code.matchAll(/backend\.api\.(\w+)/g)) used.add(command);
    for (const [, block] of code.matchAll(/subscribe\(\{([\s\S]*?)\}\)/g)) {
      for (const [, name] of block.matchAll(/(\w+):\s*\(/g)) subscribed.add(name);
    }
    expect(code, path).not.toMatch(/provide_models|offline_package_levels|set_answer_level/);
    expect(code, path).not.toMatch(
      /ingest_finished|acknowledge_removed_exclusions|list_removed_exclusions/,
    );
  }
  expect([...used].filter((c) => !commands.has(c))).toEqual([]);
  expect([...subscribed].filter((e) => !events.has(e))).toEqual([]);
  const listens = sources().filter(({ text }) => /backend\.listen/.test(text));
  expect(listens.map((s) => s.path.slice(DIR.length + 1))).toEqual(["subscribe.ts"]);
});

test("L01 the entry files of the places take no props", () => {
  for (const file of [
    "library/Library.svelte",
    "settings/Settings.svelte",
    "settings/Setup.svelte",
  ]) {
    const text = readFileSync(join(process.cwd(), file), "utf8");
    expect(text, file).not.toMatch(/\$props\(/);
  }
});

test("L32 nothing is inserted as HTML", () => {
  for (const { path, text } of sources()) {
    expect(withoutComments(text), path).not.toMatch(
      /\{@html|innerHTML|outerHTML|insertAdjacentHTML/,
    );
  }
});

test("L37 L54 colours, fonts and sizes only from the tokens", () => {
  for (const { path, text } of sources().filter((s) => s.path.endsWith(".svelte"))) {
    const css = styles(text);
    expect(css, path).not.toMatch(
      /#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(|(?<![\w-])(white|black)(?![\w-])/,
    );
    // Sizes: 1px lines and the pattern for invisible text only.
    const sizes = [...css.matchAll(/-?\d*\.?\d+(px|rem|em|pt)\b/g)].map((m) => m[0]);
    expect(
      sizes.filter((s) => s !== "1px" && s !== "-1px"),
      path,
    ).toEqual([]);
    for (const [, value] of css.matchAll(/font-family:\s*([^;]+);/g)) {
      expect(value.trim(), path).toMatch(/^var\(--font-[a-z]+\)$/);
    }
    for (const [, value] of css.matchAll(/font-size:\s*([^;]+);/g)) {
      expect(value.trim(), path).toMatch(/^var\(--text-[a-z-]+\)$/);
    }
    // No size in the markup either (icons keep their default size).
    expect(withoutComments(text.replace(/<style>[\s\S]*<\/style>/, "")), path).not.toMatch(
      /\bsize=\{?\d/,
    );
  }
});

test("L39 no display texts in the code: German letters only in the translation files", () => {
  for (const { path, text } of sources()) {
    expect(withoutComments(text), path).not.toMatch(/[äöüÄÖÜß„“]/);
  }
});

test("L47 no user or temp paths besides the mock's examples; UTF-8 without BOM and LF", () => {
  for (const path of files()) {
    const bytes = readFileSync(path);
    const text = bytes.toString("utf8");
    expect(bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf, path).toBe(false);
    expect(text.includes("\r\n"), path).toBe(false);
    // The example user of the mock backend is the only user folder (C:\Users\Beispiel).
    expect(text, path).not.toMatch(/[A-Z]:\\{1,2}Users\\{1,2}(?!Beispiel)\w/);
    expect(text, path).not.toMatch(/AppData\\{1,2}Local\\{1,2}Temp|\/tmp\//i);
  }
});
