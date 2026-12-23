// Collects the license texts of the web interface that llama.cpp builds into
// libllama-server-impl.dylib (tools/ui of tag b12359, bundled by Vite into asset_0…).
// Run once by hand; the output, THIRD-PARTY.txt next to this file, is checked in and
// read by app/bundle/notices.mjs. Nothing is built or published:
//
//   git clone --depth 1 --branch b12359 --filter=blob:none --sparse \
//     https://github.com/ggml-org/llama.cpp.git src
//   (cd src && git sparse-checkout set tools/ui)
//   (cd src/tools/ui && npm ci --ignore-scripts)
//   node collect.mjs src/tools/ui > THIRD-PARTY.txt
//
// Every package in tools/ui/package.json is a devDependency (Vite bundles them), so the
// split of package.json cannot tell what ships. Taken instead: the packages that the
// sources of src/ import (without tests and stories), the CSS imports and plugins of
// src/app.css, the runtime of SvelteKit, Svelte and the service worker (workbox), and
// everything these need at run time (`dependencies` of package-lock.json, transitively;
// optional dependencies are native Node builds such as @napi-rs/canvas, not bundled; peer dependencies are provided by the app and are
// roots themselves where they ship, such as Svelte). Build tools (Vite, Rollup, esbuild,
// compilers, linters, Storybook, test runners) stay out; of the PWA plugins, which run at
// build time, only the packages themselves are taken (their client part is in them and
// in workbox-window). The result is a superset of what Vite bundles: the server and Node
// parts of a package (for example of @modelcontextprotocol/sdk) are in it. Plus the three folders
// under src/lib/vendors/, which are copied into the bundle as source.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, posix } from "node:path";

const ui = process.argv[2];
if (!ui) {
  console.error("usage: collect.mjs <tools/ui>");
  process.exit(2);
}
const lock = JSON.parse(readFileSync(join(ui, "package-lock.json"), "utf8"));
const packages = lock.packages;

// Package names imported by the sources (bare specifiers, without tests and stories).
const files = execFileSync(
  "find",
  [join(ui, "src"), "-type", "f", "(", "-name", "*.ts", "-o", "-name", "*.js", "-o", "-name", "*.svelte", ")"],
  { encoding: "utf8" },
)
  .split("\n")
  .filter((f) => f && !/\.(stories|test|spec)\./.test(f));
const roots = new Set();
const specifier = /(?:from|import)\s*\(?\s*['"]([^'"]+)['"]/g;
for (const file of files) {
  for (const [, spec] of readFileSync(file, "utf8").matchAll(specifier)) {
    if (/^[.$/]|^virtual:|^node:|\s/.test(spec)) continue;
    const parts = spec.split("?")[0].split("/");
    roots.add(spec.startsWith("@") ? parts.slice(0, 2).join("/") : parts[0]);
  }
}
for (const css of readFileSync(join(ui, "src", "app.css"), "utf8").matchAll(/@(?:import|plugin)\s+'([^.'][^']*)'/g)) {
  roots.add(css[1]);
}
// Runtime that the build adds without an import in src/: SvelteKit's client, Svelte,
// the service worker of vite-plugin-pwa (workbox) and its registration.
for (const name of ["@sveltejs/kit", "svelte", "workbox-window", "workbox-precaching", "workbox-routing", "workbox-core", "workbox-strategies"]) {
  roots.add(name);
}

// Node's resolution in the lock: nearest node_modules/<name> upwards from `from`.
function resolve(name, from) {
  let dir = from;
  for (;;) {
    const key = posix.join(dir, "node_modules", name);
    if (packages[key]) return key;
    if (dir === "") return null;
    const i = dir.lastIndexOf("/node_modules/");
    dir = i < 0 ? "" : dir.slice(0, i);
  }
}

const taken = new Map(); // lock key -> entry
const missing = [];
const queue = [];
const alone = new Set(["@vite-pwa/sveltekit", "vite-plugin-pwa"]);
for (const name of roots) {
  const key = resolve(name, "");
  if (!key) missing.push(name);
  else if (alone.has(name)) taken.set(key, packages[key]);
  else queue.push(key);
}
while (queue.length > 0) {
  const key = queue.pop();
  if (taken.has(key)) continue;
  const entry = packages[key];
  taken.set(key, entry);
  const deps = { ...entry.dependencies };
  for (const name of Object.keys(deps)) {
    const dep = resolve(name, key);
    if (dep) queue.push(dep);
  }
}

const rule = "-".repeat(79);
const out = [];
const byName = [...taken.entries()]
  .map(([key, entry]) => ({ key, name: key.slice(key.lastIndexOf("node_modules/") + 13), entry }))
  .sort((a, b) => `${a.name} ${a.entry.version}`.localeCompare(`${b.name} ${b.entry.version}`));
const seen = new Set();
let withoutFile = [];
for (const { key, name, entry } of byName) {
  const id = `${name} ${entry.version}`;
  if (seen.has(id)) continue;
  seen.add(id);
  const dir = join(ui, key);
  const licenses = existsSync(dir)
    ? readdirSync(dir).filter((n) => /^(LICEN[CS]E|COPYING|NOTICE)/i.test(n) && !/\.spdx$/i.test(n)).sort()
    : [];
  const spdx = entry.license ?? "unknown";
  if (licenses.length === 0) withoutFile.push(id);
  out.push(
    `${rule}\n${id} (${spdx})\n${rule}\n\n` +
      (licenses.length > 0
        ? licenses
            .map((n) => `${n}:\n\n${readFileSync(join(dir, n), "utf8").replace(/\r\n/g, "\n").trimEnd()}`)
            .join("\n\n")
        : `The package carries no license file; its package.json states the license ${spdx}` +
          `${author(dir)}. For MIT see the text at the top.`),
  );
}
function author(dir) {
  const pkg = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
  const a = typeof pkg.author === "string" ? pkg.author : pkg.author?.name;
  return a ? ` and the author ${a}` : "";
}
const mit = `MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy of this
software and associated documentation files (the "Software"), to deal in the Software
without restriction, including without limitation the rights to use, copy, modify,
merge, publish, distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice shall be included in all copies
or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,
INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF
CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR
THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;
const vendors = join(ui, "src", "lib", "vendors");
for (const name of readdirSync(vendors).filter((n) => !n.includes(".json")).sort()) {
  const dir = join(vendors, name);
  for (const file of readdirSync(dir).filter((n) => /^(LICEN[CS]E|COPYING|NOTICE)/i.test(n)).sort()) {
    out.push(`${rule}\n${name} (src/lib/vendors/${name}, copied into the bundle)\n${rule}\n\n${file}:\n\n${readFileSync(join(dir, file), "utf8").replace(/\r\n/g, "\n").trimEnd()}`);
  }
}
console.log(
  `Web interface of llama-server (llama.cpp b12359, tools/ui), built into ` +
    `libllama-server-impl.dylib: ${seen.size} npm packages and the folders under ` +
    `src/lib/vendors. Collected by app/bundle/licenses/llama.cpp/webui/collect.mjs.` +
    (missing.length > 0
      ? `\nImported but not in package-lock.json (vendored below, or types only): ${missing.join(", ")}.`
      : "") +
    (withoutFile.length > 0
      ? `\nWithout license file in the package: ${withoutFile.join(", ")}.\n\n` +
        `Text of the MIT License for the packages above that state MIT without a file ` +
        `(copyright: their authors):\n\n${mit}`
      : "") +
    `\n\n${out.join("\n\n")}`,
);
console.error(`${seen.size} packages, ${withoutFile.length} without file, missing roots: ${missing.join(", ")}`);
