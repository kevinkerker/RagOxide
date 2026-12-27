// Renders the icon files of the app from the two SVG drawings next to this script
// (ADR 0329). `tauri icon` scales a single picture; here sizes up to 32 px use the
// simplified drawing. Needs macOS (iconutil), the installed packages of ui/ and the Chromium
// of Playwright (`pnpm exec playwright install chromium` in ui/):
//
//   node app/icons/source/render.mjs
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

const source = import.meta.dirname;
const icons = join(source, "..");
const require = createRequire(join(icons, "../../ui/package.json"));
const { chromium } = require("@playwright/test");

const large = readFileSync(join(source, "icon.svg"), "utf8");
const small = readFileSync(join(source, "icon-small.svg"), "utf8");

const browser = await chromium.launch();
const page = await browser.newPage();

/** PNG with alpha; `bleed` cuts the margin of the macOS grid away (Windows has none). */
async function png(size, { bleed = false } = {}) {
  let svg = size <= 32 ? small : large;
  if (bleed) svg = svg.replace('viewBox="0 0 1024 1024"', 'viewBox="100 100 824 824"');
  svg = svg.replace("<svg ", `<svg width="${size}" height="${size}" style="display:block" `);
  await page.setViewportSize({ width: size, height: size });
  await page.setContent(`<body style="margin:0">${svg}</body>`);
  return page.screenshot({ omitBackground: true });
}

// macOS
const work = mkdtempSync(join(tmpdir(), "ragoxide-icon-"));
const iconset = join(work, "icon.iconset");
mkdirSync(iconset);
for (const size of [16, 32, 128, 256, 512]) {
  // No 16 and 32 px entries at 1x: iconutil stores them with wrong edge colours, and
  // macOS 27 then puts the icon into a grey frame. Without them macOS scales by itself.
  if (size > 32) writeFileSync(join(iconset, `icon_${size}x${size}.png`), await png(size));
  writeFileSync(join(iconset, `icon_${size}x${size}@2x.png`), await png(size * 2));
}
execFileSync("iconutil", ["-c", "icns", iconset, "-o", join(icons, "icon.icns")]);
rmSync(work, { recursive: true });

// PNGs named in tauri.conf.json, and icon.png
writeFileSync(join(icons, "32x32.png"), await png(32));
writeFileSync(join(icons, "128x128.png"), await png(128));
writeFileSync(join(icons, "128x128@2x.png"), await png(256));
writeFileSync(join(icons, "icon.png"), await png(512));

// Windows: ICO with PNG entries.
const sizes = [32, 16, 24, 48, 64, 256];
const images = [];
for (const size of sizes) images.push(await png(size, { bleed: true }));
const header = Buffer.alloc(6 + 16 * sizes.length);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(sizes.length, 4);
let offset = header.length;
sizes.forEach((size, i) => {
  const at = 6 + 16 * i;
  header.writeUInt8(size % 256, at);
  header.writeUInt8(size % 256, at + 1);
  header.writeUInt16LE(1, at + 4);
  header.writeUInt16LE(32, at + 6);
  header.writeUInt32LE(images[i].length, at + 8);
  header.writeUInt32LE(offset, at + 12);
  offset += images[i].length;
});
writeFileSync(join(icons, "icon.ico"), Buffer.concat([header, ...images]));

await browser.close();
