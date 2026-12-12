// The pure functions of the library (definitions "Gruppen und Reihenfolge", "Pfadvergleich
// in L"; L07, L11, L12, L13).
import { expect, test } from "vitest";
import type { DocumentRecord, LibraryScope } from "$api";
import {
  compareKeys,
  countIn,
  pathKey,
  removedWith,
  sectionsOf,
  stateOf,
  subfolderOf,
  visibleRows,
  within,
} from "./model";

function doc(path: string, status: DocumentRecord["status"] = { type: "indexed", chunks: 1 }) {
  return {
    id: `id-${path}`,
    path,
    format: "pdf",
    title: null,
    content_hash: status.type === "indexed" ? "h" : null,
    size_bytes: null,
    modified_at: null,
    status,
  } as DocumentRecord;
}

const scope = (folders: string[], excluded: string[] = []): LibraryScope => ({
  folders: folders.map((path) => ({ path, status: { type: "available" } })),
  excluded,
});

test("paths compare by whole parts, without case and normal form", () => {
  expect(within(pathKey("C:\\Ablage2\\a.pdf"), pathKey("C:\\Ablage"))).toBe(false);
  expect(within(pathKey("C:\\ABLAGE\\a.pdf"), pathKey("c:\\ablage"))).toBe(true);
  expect(within(pathKey("C:\\Ablage"), pathKey("C:\\Ablage\\"))).toBe(true);
  // "Übergabe" in NFD and in NFC is the same folder.
  const nfd = "C:\\U\u0308bergabe";
  expect(within(pathKey(`${nfd}\\x.pdf`), pathKey("C:\\Übergabe"))).toBe(true);
  expect(within(pathKey("D:\\x.pdf"), pathKey("D:\\"))).toBe(true);
});

test("keys are ordered by code point, also beyond U+FFFF", () => {
  const keys = ["b", "a", "\u{1F600}", "\uFF21", "ä", "A"].map((k) => k.toLowerCase());
  expect(keys.sort(compareKeys)).toEqual(["a", "a", "b", "ä", "\uFF41", "\u{1F600}"]);
});

test("rows: excluded documents leave at once, outside documents stay unless their folder was deregistered here", () => {
  const documents = [
    doc("C:\\Ablage\\a.pdf"),
    doc("C:\\Ablage\\Alt\\b.pdf"),
    doc("C:\\Weg\\c.pdf"),
    doc("C:\\Fremd\\d.pdf"),
  ];
  const rows = visibleRows(documents, scope(["C:\\Ablage"], ["C:\\Ablage\\Alt"]), [
    pathKey("C:\\Weg"),
  ]);
  expect(rows.map((r) => r.name)).toEqual(["a.pdf", "d.pdf"]);
  expect(rows.map((r) => r.folder)).toEqual(["C:\\Ablage", null]);
});

test("groups by watched folder in scope order, inside by subfolder, sorted; outside last", () => {
  const documents = [
    doc("C:\\Ablage\\z.pdf"),
    doc("C:\\Ablage\\Protokolle\\b.pdf"),
    doc("C:\\Ablage\\a.pdf"),
    doc("C:\\Ablage\\Ältere\\c.pdf"),
    doc("D:\\Zweiter\\x.pdf"),
    doc("E:\\Sonst\\y.pdf"),
  ];
  const s = scope(["D:\\Zweiter", "C:\\Ablage"]);
  const sections = sectionsOf(visibleRows(documents, s), s);
  expect(sections.map((x) => x.folder)).toEqual(["D:\\Zweiter", "C:\\Ablage", null]);
  expect(sections[1].groups.map((g) => g.subfolder)).toEqual(["", "Protokolle", "Ältere"]);
  expect(sections[1].groups[0].rows.map((r) => r.name)).toEqual(["a.pdf", "z.pdf"]);
});

test("nested folders: a document belongs to the innermost one; deregistering the outer one keeps it", () => {
  const documents = [
    doc("C:\\Ablage\\a.pdf"),
    doc("C:\\Ablage\\Sub\\b.pdf"),
    doc("C:\\Ablage\\Sub\\c.pdf"),
  ];
  const s = scope(["C:\\Ablage", "C:\\Ablage\\Sub"]);
  const rows = visibleRows(documents, s);
  expect(rows.map((r) => r.folder)).toEqual(["C:\\Ablage", "C:\\Ablage\\Sub", "C:\\Ablage\\Sub"]);
  expect(countIn(rows, "C:\\Ablage")).toBe(3);
  expect(removedWith(rows, s, "C:\\Ablage")).toBe(1);
  expect(removedWith(rows, s, "C:\\Ablage\\Sub")).toBe(0);
  expect(subfolderOf(rows[0])).toBeNull();
  expect(subfolderOf(rows[1])).toBeNull();
  const flat = visibleRows(documents, scope(["C:\\Ablage"]));
  expect(subfolderOf(flat[1])).toEqual({ path: "C:\\Ablage\\Sub", name: "Sub" });
});

test("the state of a row: a running stage first, then the record", () => {
  expect(stateOf(doc("a"), "parsing")).toBe("parsing");
  expect(stateOf(doc("a"), "queued")).toBe("queued");
  expect(stateOf(doc("a", { type: "queued" }), undefined)).toBe("queued");
  expect(stateOf(doc("a", { type: "failed", kind: "parse", message: "" }), undefined)).toBe(
    "failed",
  );
  expect(stateOf(doc("a", { type: "failed", kind: "io", message: "" }), "embedding")).toBe(
    "embedding",
  );
  expect(stateOf(doc("a"), undefined)).toBe("indexed");
});
