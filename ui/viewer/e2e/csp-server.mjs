// Static server for the built bundle with the Content Security Policy of the app as a
// header on every answer, worker and loaded modules included (M47, F-M1). The policy is
// read word for word from app/tauri.conf.json. The browser tests add a report address
// (`report-uri`, changes nothing of what the policy allows) to also see violations inside
// the pdf.js worker, which the page itself does not hear.
//
//   node viewer/e2e/csp-server.mjs <dist folder> <port>
import { readFileSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join, normalize, resolve, sep } from "node:path";

const here = import.meta.dirname;
const config = JSON.parse(readFileSync(join(here, "../../../app/tauri.conf.json"), "utf8"));
export const CSP = config.app.security.csp;

const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".woff2": "font/woff2",
  ".txt": "text/plain; charset=utf-8",
  ".json": "application/json",
  ".svg": "image/svg+xml",
  ".png": "image/png",
};

const REPORT_PATH = "/__csp-report";

/**
 * Serves `root` on `port` with the policy; resolves to the server once it listens.
 * `onRequest(path)` hears every request, `onReport(report)` every violation report; with
 * `onReport` the policy carries the report address.
 */
export function serve(root, port, { onRequest, onReport } = {}) {
  const base = resolve(root);
  const policy = onReport ? `${CSP}; report-uri ${REPORT_PATH}` : CSP;
  const server = createServer((request, response) => {
    const path = decodeURIComponent((request.url ?? "/").split("?")[0]);
    if (path === REPORT_PATH) {
      let body = "";
      request.on("data", (part) => (body += part));
      request.on("end", () => {
        try {
          onReport?.(JSON.parse(body));
        } catch {
          onReport?.({ unreadable: body });
        }
        response.writeHead(204).end();
      });
      return;
    }
    onRequest?.(path);
    let file = normalize(join(base, path === "/" ? "index.html" : path));
    if (!file.startsWith(base + sep) && file !== base) {
      response.writeHead(403).end();
      return;
    }
    try {
      if (statSync(file).isDirectory()) file = join(file, "index.html");
      const body = readFileSync(file);
      response.writeHead(200, {
        "Content-Type": TYPES[extname(file)] ?? "text/plain; charset=utf-8",
        "Content-Security-Policy": policy,
        "Cache-Control": "no-store",
      });
      response.end(body);
    } catch {
      response.writeHead(404, { "Content-Security-Policy": policy }).end();
    }
  });
  return new Promise((done) => server.listen(port, "127.0.0.1", () => done(server)));
}

if (process.argv[1] && resolve(process.argv[1]) === resolve(import.meta.filename)) {
  const [root = "dist", port = "4180"] = process.argv.slice(2);
  await serve(root, Number(port));
  console.log(`http://127.0.0.1:${port}/ with CSP: ${CSP}`);
}
