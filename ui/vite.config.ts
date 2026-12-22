import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { svelteTesting } from "@testing-library/svelte/vite";
import type { Plugin } from "vite";
import { defineConfig } from "vitest/config";

const dir = (path: string) => fileURLToPath(new URL(path, import.meta.url));

/**
 * The SIL OFL 1.1 asks that the licence travels with the font (ADR 0030): the build puts
 * shell/fonts/OFL.txt next to the font files as assets/OFL.txt, so the app bundle has it.
 */
function fontLicence(): Plugin {
  return {
    name: "ragoxide-font-licence",
    apply: "build",
    generateBundle() {
      this.emitFile({
        type: "asset",
        fileName: "assets/OFL.txt",
        source: readFileSync(dir("./shell/fonts/OFL.txt")),
      });
    },
  };
}

/**
 * pdf.js with `useWasm: false` imports its decoders for CCITT, JBIG2 and JPEG 2000 from a
 * fixed, unhashed path (ADR 0218): the build puts them unchanged under assets/pdfjs/,
 * with the licences of the bundled character maps and standard fonts (ADR 0219), and the
 * dev server serves the same files there.
 */
function pdfjsAssets(): Plugin {
  const files = [
    "wasm/jbig2_nowasm_fallback.js",
    "wasm/openjpeg_nowasm_fallback.js",
    "cmaps/LICENSE",
    "standard_fonts/LICENSE_FOXIT",
    "standard_fonts/LICENSE_LIBERATION",
  ];
  const published = (file: string) => file.replace(/^wasm\//, "");
  const read = (file: string) => readFileSync(dir(`./node_modules/pdfjs-dist/${file}`));
  return {
    name: "ragoxide-pdfjs-assets",
    configureServer(server) {
      server.middlewares.use("/assets/pdfjs/", (request, response, next) => {
        const file = files.find((f) => `/${published(f)}` === request.url?.split("?")[0]);
        if (!file) return next();
        response.setHeader("Content-Type", file.endsWith(".js") ? "text/javascript" : "text/plain");
        response.end(read(file));
      });
    },
    generateBundle() {
      for (const file of files) {
        this.emitFile({
          type: "asset",
          fileName: `assets/pdfjs/${published(file)}`,
          source: read(file),
        });
      }
    },
  };
}

export default defineConfig(({ command }) => ({
  plugins: [svelte(), svelteTesting(), fontLicence(), pdfjsAssets()],
  // The mock backend stays out of the bundle of the app (ADR 0250): the Tauri CLI sets
  // TAURI_ENV_PLATFORM for `beforeBuildCommand`. Dev server, tests and the bundle tests in
  // the browser keep it; RAGOXIDE_MOCK_BACKEND=0 leaves it out of any build.
  define: {
    __RAGOXIDE_MOCK_BACKEND__: JSON.stringify(
      command === "serve" ||
        (!process.env.TAURI_ENV_PLATFORM && process.env.RAGOXIDE_MOCK_BACKEND !== "0"),
    ),
  },

  resolve: {
    alias: {
      $api: dir("./api"),
      $shell: dir("./shell"),
    },
  },
  // The Tauri CLI expects a fixed port and must see compiler errors in its own output.
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    // The mock backend reads the fixtures in ../kb-core/testdata.
    fs: { allow: [dir("..")] },
  },
  build: {
    target: "es2022",
    outDir: "dist",
    emptyOutDir: true,
    // The mock modules and their fixtures only compute data at load time; marked free of
    // side effects, they drop out of a bundle that does not use them (ADR 0250).
    rollupOptions: {
      treeshake: {
        moduleSideEffects: (id: string) =>
          !/[\\/]api[\\/]mock[\\/]|[\\/]kb-core[\\/]testdata[\\/]/.test(id),
      },
    },
  },
  test: {
    environment: "jsdom",
    setupFiles: ["./vitest.setup.ts"],
    include: ["{api,shell,chat,library,viewer,settings}/**/*.test.ts"],
  },
}));
