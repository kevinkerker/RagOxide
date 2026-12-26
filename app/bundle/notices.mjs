// Writes the notices file of the package (F-O12, F-O12-mac, ADR 0272): every license
// text of the third-party parts that ship with the app, gathered in one file.
//
//   node app/bundle/notices.mjs <out> <llama-server folder> <cargo-about json>...
//
// The cargo-about files (one per cargo call of the build: app, parse worker, watchdog,
// MCP program;
// app/bundle/about.toml) cover the Rust crates. Added: NOTICE files of the crates
// (Apache-2.0, section 4 d), where the source of MPL-2.0 crates is (MPL-2.0, section
// 3.2), the license files of docling-pdf's data, the npm packages of the interface
// (`pnpm licenses list --prod`), the pdf.js parts from the report of package M, Literata,
// the license of llama.cpp with the parts of other authors in its own build and ONNX
// Runtime. A missing file is an
// error, never a gap in the notices.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const [out, llamaDir, ...aboutFiles] = process.argv.slice(2);
if (!out || !llamaDir || aboutFiles.length === 0) {
  console.error("usage: notices.mjs <out> <llama-server folder> <cargo-about json>...");
  process.exit(2);
}
const repo = fileURLToPath(new URL("../..", import.meta.url));
const ui = join(repo, "ui");

function read(path) {
  if (!existsSync(path)) throw new Error(`missing license file: ${path}`);
  return readFileSync(path, "utf8").replace(/\r\n/g, "\n").trimEnd();
}

const rule = "=".repeat(79);
const sections = [];
function section(title, ...bodies) {
  sections.push(`${rule}\n${title}\n${rule}\n\n${bodies.join("\n\n")}`);
}

// ---------------------------------------------------------------- Rust crates

const crates = new Map(); // id -> package
const texts = new Map(); // license text -> { names: Set, crates: Set }
for (const file of aboutFiles) {
  const about = JSON.parse(readFileSync(file, "utf8"));
  for (const { package: pkg } of about.crates) crates.set(pkg.id, pkg);
  for (const license of about.licenses) {
    const text = license.text.replace(/\r\n/g, "\n").trimEnd();
    const entry = texts.get(text) ?? { names: new Set(), crates: new Set() };
    entry.names.add(license.id);
    for (const { crate } of license.used_by) entry.crates.add(`${crate.name} ${crate.version}`);
    texts.set(text, entry);
  }
}
const sorted = (set) => [...set].sort((a, b) => a.localeCompare(b));
const crateList = [...crates.values()].sort((a, b) =>
  `${a.name} ${a.version}`.localeCompare(`${b.name} ${b.version}`),
);

const rustBodies = [
  "The programs of RagOxide (the app, kb-parse-worker, kb-llm-watchdog, ragoxide-mcp) " +
    "contain the " +
    "following Rust crates:\n\n" +
    crateList.map((c) => `  ${c.name} ${c.version} (${c.license ?? "see below"})`).join("\n"),
];
for (const [text, { names, crates: users }] of [...texts].sort((a, b) =>
  sorted(a[1].names)[0].localeCompare(sorted(b[1].names)[0]),
)) {
  rustBodies.push(
    `${"-".repeat(79)}\n${sorted(names).join(", ")}, used by: ${sorted(users).join(", ")}\n${"-".repeat(79)}\n\n${text}`,
  );
}
section("Rust crates", ...rustBodies);

const notices = [];
for (const pkg of crateList) {
  const dir = dirname(pkg.manifest_path);
  for (const name of readdirSync(dir).filter((n) => /^NOTICE/i.test(n)).sort()) {
    notices.push(`${pkg.name} ${pkg.version}, ${name}:\n\n${read(join(dir, name))}`);
  }
}
if (notices.length > 0) section("NOTICE files of Rust crates (Apache-2.0, section 4 d)", ...notices);

const mpl = crateList.filter((c) => /MPL-2\.0/.test(c.license ?? ""));
if (mpl.length > 0) {
  section(
    "Source code of MPL-2.0 crates (MPL-2.0, section 3.2)",
    "The source code of these crates is available at:\n\n" +
      mpl
        .map(
          (c) =>
            `  ${c.name} ${c.version}: https://crates.io/crates/${c.name}/${c.version}` +
            (c.repository ? ` (repository ${c.repository})` : ""),
        )
        .join("\n"),
  );
}

const docling = crateList.find((c) => c.name === "docling-pdf");
if (!docling) throw new Error("docling-pdf is not among the crates of the parse worker");
const doclingData = join(dirname(docling.manifest_path), "data");
section(
  "Data files of docling-pdf (parse worker)",
  ...["adobe-glyph-list", "mapping-resources-pdf"].map(
    (name) => `${name}:\n\n${read(join(doclingData, name, "LICENSE.txt"))}`,
  ),
);

// ---------------------------------------------------------------- interface (npm)

const pnpm = process.platform === "win32" ? "pnpm.cmd" : "pnpm";
const listed = JSON.parse(
  execFileSync(pnpm, ["licenses", "list", "--prod", "--json"], { cwd: ui, encoding: "utf8" }),
);
const npmBodies = [];
for (const pkg of Object.values(listed)
  .flat()
  .sort((a, b) => a.name.localeCompare(b.name))) {
  for (const [i, path] of pkg.paths.entries()) {
    const files = readdirSync(path)
      .filter((n) => /^(LICEN[CS]E|COPYING|NOTICE)/i.test(n) && !n.endsWith(".spdx"))
      .sort();
    if (files.length === 0) throw new Error(`no license file in ${path}`);
    for (const file of files) {
      npmBodies.push(
        `${pkg.name} ${pkg.versions[i]} (${pkg.license}), ${file}:\n\n${read(join(path, file))}`,
      );
    }
  }
}
section("JavaScript packages of the interface", ...npmBodies);

const pdfjs = listed["Apache-2.0"]?.find((p) => p.name === "pdfjs-dist")?.paths[0];
if (!pdfjs) throw new Error("pdfjs-dist is not among the packages of the interface");
section(
  "Parts of pdf.js in the interface (report of package M, ADR 0272)",
  ...[
    ["JBIG2 decoder (PDFium)", "wasm/LICENSE_JBIG2"],
    ["JBIG2 decoder, changes by Mozilla", "wasm/LICENSE_PDFJS_JBIG2"],
    ["JPEG 2000 decoder (OpenJPEG)", "wasm/LICENSE_OPENJPEG"],
    ["JPEG 2000 decoder, changes by Mozilla", "wasm/LICENSE_PDFJS_OPENJPEG"],
    ["Character maps (Adobe)", "cmaps/LICENSE"],
    ["Standard fonts (Foxit)", "standard_fonts/LICENSE_FOXIT"],
    ["Standard fonts (Liberation)", "standard_fonts/LICENSE_LIBERATION"],
  ].map(([title, file]) => `${title}, ${file}:\n\n${read(join(pdfjs, file))}`),
);

section("Literata (font of the interface)", read(join(ui, "shell", "fonts", "OFL.txt")));

// ---------------------------------------------------------------- runtimes

const llamaLicenses = readdirSync(llamaDir)
  .filter((n) => /^(LICEN[CS]E|COPYING|NOTICE)/i.test(n))
  .sort();
if (llamaLicenses.length === 0) throw new Error(`no license file in ${llamaDir}`);
// Parts of other authors in the own build of llama-server (ADR 0315; commit b1b770d90 of
// llama.cpp b12359): every notice in the files of the build, listed by
// app/bundle/scan-llama-notices.sh and classified in app/BERICHT.md (Nacharbeit B12).
// Without TLS and without web interface.
const llamaParts = join(repo, "app", "bundle", "licenses", "llama.cpp");
section(
  "llama.cpp (llama-server, own build)",
  ...llamaLicenses.map((n) => `${n}:\n\n${read(join(llamaDir, n))}`),
  ...[
    ["cpp-httplib (HTTP server)", "cpp-httplib.LICENSE"],
    ["nlohmann/json", "nlohmann-json.LICENSE"],
    ["Parts of other authors in nlohmann/json (Hoehrmann, Loitsch, Hedley, Abseil, range-v3)", "nlohmann-json-parts.LICENSE"],
    ["miniaudio (multimodal input)", "miniaudio.LICENSE"],
    ["Parts named inside miniaudio (Tonic, MurmurHash3, dr_libs)", "miniaudio-parts.LICENSE"],
    ["stb_image (multimodal input)", "stb_image.LICENSE"],
    ["Independent JPEG Group (IDCT in stb_image)", "ijg.LICENSE"],
    ["subprocess.h by sheredom", "subprocess.LICENSE"],
    ["SHA-256 by Igor Pavlov (vendor/hash)", "sha256.LICENSE"],
    ["rotate-bits (vendor/hash, used by SHA-256)", "rotate-bits.LICENSE"],
    ["base64.hpp (common/base64.hpp)", "base64.LICENSE"],
    ["tinyBLAS of llamafile (ggml/src/ggml-cpu/llamafile/sgemm.cpp)", "llamafile-sgemm.LICENSE"],
    ["YaRN (ggml CPU operations and Metal shaders)", "yarn.LICENSE"],
    ["BPE tokenizer adapted from ggllm.cpp", "ggllm.LICENSE"],
    ["expf routines adapted from Arm optimized-routines (ggml-cpu/vec.h)", "arm-optimized-routines.LICENSE"],
    ["FP16 conversion after Maratyszcza/FP16 (ggml-impl.h)", "fp16.LICENSE"],
    ["Image resampling adapted from Pillow (tools/mtmd/mtmd-image.cpp)", "pillow.LICENSE"],
    ["Audio code copied from whisper.cpp (tools/mtmd/mtmd-audio.cpp)", "whisper.cpp.LICENSE"],
    ["DRY sampler ported from koboldcpp (src/llama-sampler.cpp)", "dry-koboldcpp.LICENSE"],
    ["Unicode data (src/unicode-data.cpp, from the Unicode Character Database)", "unicode.LICENSE"],
  ].map(([title, file]) => `${title}:\n\n${read(join(llamaParts, file))}`),
);

const ort = join(repo, "app", "bundle", "licenses", "onnxruntime");
section(
  "ONNX Runtime 1.31.0 (linked statically through the ort crate)",
  `LICENSE:\n\n${read(join(ort, "LICENSE"))}`,
  `ThirdPartyNotices.txt:\n\n${read(join(ort, "ThirdPartyNotices.txt"))}`,
);

writeFileSync(
  out,
  "RagOxide: notices and license texts of third-party parts\n\n" +
    "RagOxide itself is licensed under FSL-1.1-ALv2 (LICENSE.md). The models are not " +
    "part of the package.\n\n" +
    sections.join("\n\n") +
    "\n",
);
console.log(`${out}: ${crates.size} crates, ${sections.length} sections`);
