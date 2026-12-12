// Searches in the code of the view (M02, M03, M06, M17, M28, M47, M49, M56, M58, M67): the
// rules a reader can check line by line, checked by machine.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { describe, expect, test } from "vitest";
import { CMAPS, STANDARD_FONTS } from "./pdf/binary-data";

const HERE = import.meta.dirname;
const UI = join(HERE, "..");

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "testdata" ? [] : files(path);
    return /\.(ts|svelte|mjs|json|md)$/.test(name) ? [path] : [];
  });
}

/** The test data: parser output and generators, binary files aside (M67). */
function testdata(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return testdata(path);
    return /\.(json|py)$/.test(name) ? [path] : [];
  });
}

const all = files(HERE);
const code = all.filter((f) => /\.(ts|svelte|mjs)$/.test(f));
const shipped = code.filter((f) => !/\.test\.(ts|svelte)$|[\\/]e2e[\\/]|testkit\.ts$/.test(f));
const read = (f: string) => readFileSync(f, "utf8");
const name = (f: string) => relative(HERE, f);

function offenders(list: string[], pattern: RegExp): string[] {
  return list.flatMap((f) =>
    read(f)
      .split("\n")
      .flatMap((line, i) => (pattern.test(line) ? [`${name(f)}:${i + 1}: ${line.trim()}`] : [])),
  );
}

describe("boundaries", () => {
  test("shared code only through $api and $shell, also in tests; nothing of K, L or settings (M02)", () => {
    expect(
      offenders(code, /from\s+["'](\.\.\/\.\.\/|\.\.\/(chat|library|settings|shell|api)\b)/),
    ).toEqual([]);
    expect(offenders(code, /from\s+["']\$(shell|api)\//)).toEqual([]);
    expect(offenders(code, /from\s+["']\.\.\/(chat|library|settings)/)).toEqual([]);
  });

  test("backend: only the four document commands, no events (M03)", () => {
    const used = shipped.flatMap((f) =>
      [...read(f).matchAll(/backend\.api\.(\w+)/g)].map((m) => m[1]),
    );
    expect(new Set(used)).toEqual(
      new Set(["get_document", "document_file", "open_document", "reveal_document"]),
    );
    expect(offenders(shipped, /backend\.listen|\.listen\(/)).toEqual([]);
  });

  test("no class head, no h2 and no ul in the markup (M06, F-M20)", () => {
    const svelte = shipped.filter((f) => f.endsWith(".svelte"));
    expect(offenders(svelte, /class="[^"]*\bhead\b|class:head\b|<h2\b|<ul\b|\.head\b/)).toEqual([]);
  });

  test("never as HTML (M28)", () => {
    expect(offenders(shipped, /\{@html|innerHTML|outerHTML|insertAdjacentHTML/)).toEqual([]);
  });

  test("no storage of bytes or paths (M49) and no eval (M47)", () => {
    expect(offenders(shipped, /localStorage|sessionStorage|indexedDB|caches\./)).toEqual([]);
    expect(offenders(shipped, /\beval\(|new Function\(/)).toEqual([]);
  });

  test("no fetch for character maps, fonts or decoders (M17, M48)", () => {
    // `fetch` of the BinaryDataFactory is the method pdf.js calls; it reads from the bundle.
    expect(offenders(shipped, /(?<!async )\bfetch\(|XMLHttpRequest/)).toEqual([]);
  });
});

describe("design and texts", () => {
  test("only tokens for colours, fonts and sizes; 1-px lines allowed (M56)", () => {
    const styles = shipped
      .filter((f) => f.endsWith(".svelte"))
      .flatMap((f) => {
        const style = /<style>([\s\S]*?)<\/style>/.exec(read(f))?.[1] ?? "";
        return style.split("\n").map((line, i) => ({ where: `${name(f)} style:${i + 1}`, line }));
      });
    const bad = styles.filter(
      ({ line }) =>
        /#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(/i.test(line) ||
        /(color|background|border[\w-]*|fill|stroke)\s*:[^;]*\b(white|black)\b/.test(line) ||
        /font-family:(?!\s*var\()/.test(line) ||
        /(?<![\w-])(?!1px)\d+(\.\d+)?(px|rem|em)\b/.test(line),
    );
    expect(bad.map((b) => `${b.where}: ${b.line.trim()}`)).toEqual([]);
  });

  test("German and English have the same keys; no display text in the markup (M58)", () => {
    const keys = (value: unknown, prefix = ""): string[] =>
      typeof value === "object" && value !== null
        ? Object.entries(value).flatMap(([k, v]) => keys(v, `${prefix}${k}.`))
        : [prefix];
    const de = JSON.parse(read(join(HERE, "i18n/de.json")));
    const en = JSON.parse(read(join(HERE, "i18n/en.json")));
    expect(keys(en).sort()).toEqual(keys(de).sort());
    const texts = shipped
      .filter((f) => f.endsWith(".svelte"))
      .flatMap((f) => {
        const markup = read(f)
          .replace(/<script[\s\S]*?<\/script>/g, "")
          .replace(/<style[\s\S]*?<\/style>/g, "")
          .replace(/<!--[\s\S]*?-->/g, "")
          .replace(/&\w+;/g, "")
          .replace(/\{[^{}]*(\{[^{}]*\}[^{}]*)*\}/g, "")
          .replace(/<[^>]*>/g, " ");
        return [...markup.matchAll(/\p{L}{2,}/gu)].map((m) => `${name(f)}: ${m[0]}`);
      });
    expect(texts).toEqual([]);
  });

  test("no user or session paths (M67)", () => {
    const paths = /C:\\{1,2}Users\\{1,2}(?!Beispiel)|AppData|\\Temp\\|scratchpad/i;
    expect(
      offenders(
        [...all.filter((f) => !f.endsWith("rules.test.ts")), ...testdata(join(HERE, "testdata"))],
        paths,
      ),
    ).toEqual([]);
  });
});

describe("bundled data of pdf.js (M17, ADR 0219)", () => {
  test("every character map and standard font of pdfjs-dist is in the BinaryDataFactory list", () => {
    const dist = join(UI, "node_modules/pdfjs-dist");
    const cmaps = readdirSync(join(dist, "cmaps")).filter((f) => f.endsWith(".bcmap"));
    const fonts = readdirSync(join(dist, "standard_fonts")).filter((f) => /\.(pfb|ttf)$/.test(f));
    expect(Object.keys(CMAPS).sort()).toEqual(cmaps.sort());
    expect(Object.keys(STANDARD_FONTS).sort()).toEqual(fonts.sort());
  });
});
