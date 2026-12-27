// What the library computes from `get_scope`, `list_documents` and `ingest_progress`
// (definitions "Gruppen und Reihenfolge", "Pfadvergleich in L"): path keys, the groups of
// the list, counts per folder, the state of a document. Pure functions, no state.
import type { DocumentRecord, ErrorKind, FileStatus, LibraryScope } from "$api";

/**
 * Key of a path for comparing: lower case and NFC, without a trailing separator. `$api`
 * has no counterpart of kb-core's `path_key`, and folder paths from `get_scope` and file
 * paths from `list_documents` may differ in case and normal form.
 */
export function pathKey(path: string): string {
  const key = path.normalize("NFC").toLowerCase();
  return key.length > 3 && key.endsWith("\\") ? key.slice(0, -1) : key;
}

/** `true` if the key `key` is `dir` or lies below it, by whole path parts (`C:\Ablage2` is not in `C:\Ablage`). */
export function within(key: string, dir: string): boolean {
  return key === dir || key.startsWith(dir.endsWith("\\") ? dir : `${dir}\\`);
}

/** Last part of a path. */
export function fileName(path: string): string {
  const cut = path.replace(/\\+$/, "");
  return cut.slice(cut.lastIndexOf("\\") + 1) || cut;
}

/** The folder a path lies in. */
export function parentOf(path: string): string {
  const index = path.lastIndexOf("\\");
  return index > 0 ? path.slice(0, index) : path;
}

/** Order of keys by code point, byte-wise like UTF-8 and `list_documents`. */
export function compareKeys(a: string, b: string): number {
  if (a === b) return 0;
  const n = Math.min(a.length, b.length);
  for (let i = 0; i < n; i++) {
    const x = a.charCodeAt(i);
    const y = b.charCodeAt(i);
    if (x === y) continue;
    // UTF-16 puts characters beyond U+FFFF (surrogates) before U+E000 to U+FFFF; code
    // point order puts them after.
    const surrogateX = x >= 0xd800 && x <= 0xdfff;
    const surrogateY = y >= 0xd800 && y <= 0xdfff;
    if (surrogateX && !surrogateY && y >= 0xe000) return 1;
    if (surrogateY && !surrogateX && x >= 0xe000) return -1;
    return x - y;
  }
  return a.length - b.length;
}

/** Stage of a file in a running synchronisation, from `ingest_progress`. */
export type Stage = "queued" | "parsing" | "chunking" | "embedding" | "indexing";

/**
 * The stage a row shows for the last state of a file in progress (ADR 0328): a file that
 * waits for the pause of ADR 0326/0327 shows as waiting, whatever its stage.
 */
export function stageOf(progress: {
  status: FileStatus;
  waiting: string | null;
}): Stage | undefined {
  if (isTerminal(progress.status)) return undefined;
  return progress.waiting !== null ? "queued" : (progress.status.type as Stage);
}

/** `true` for the states that end a file in a run. */
export function isTerminal(status: FileStatus): boolean {
  return ["indexed", "unchanged", "removed", "failed"].includes(status.type);
}

/** What a row shows: read, waiting or reading (with its stage), error. */
export type DocumentState = "indexed" | Stage | "failed";

/** The filters of the list: read, in progress (queued or a running stage), errors. */
export type Category = "indexed" | "working" | "failed";

/**
 * `true` for a record that failed. An interrupted one (`cancelled`) is no failure (L29): it
 * counts as waiting, the next run reads it again.
 */
export function isFailed(record: DocumentRecord): boolean {
  return record.status.type === "failed" && record.status.kind !== "cancelled";
}

export function stateOf(record: DocumentRecord, stage: Stage | undefined): DocumentState {
  if (stage && stage !== "queued") return stage;
  if (isFailed(record) && !stage) return "failed";
  if (stage === "queued" || record.status.type !== "indexed") return "queued";
  return "indexed";
}

export function categoryOf(state: DocumentState): Category {
  return state === "indexed" ? "indexed" : state === "failed" ? "failed" : "working";
}

/** A document of the list with what the list needs about it. */
export interface Row {
  record: DocumentRecord;
  key: string;
  name: string;
  /** Lower case NFC of name and path, for the search. */
  search: string;
  /** The watched folder it is grouped under (innermost), `null` outside every folder. */
  folder: string | null;
  /** Subfolder below that folder, `""` directly in it. */
  subfolder: string;
}

/** Keys of the watched folders, in the order of `get_scope`. */
export function folderKeys(scope: LibraryScope): string[] {
  return scope.folders.map((f) => pathKey(f.path));
}

/** The innermost watched folder containing `key`, as an index into `folders`, else -1. */
function innermost(key: string, folders: string[]): number {
  let best = -1;
  for (let i = 0; i < folders.length; i++) {
    if (within(key, folders[i]) && (best < 0 || folders[i].length > folders[best].length)) {
      best = i;
    }
  }
  return best;
}

/**
 * The documents the library shows: in scope (not excluded), or outside every watched
 * folder until the next run removes them, except those of a folder deregistered in this
 * session (`hidden`), which leave at once (L07).
 */
export function visibleRows(
  documents: DocumentRecord[],
  scope: LibraryScope,
  hidden: readonly string[] = [],
): Row[] {
  const folders = folderKeys(scope);
  const excluded = scope.excluded.map(pathKey);
  const rows: Row[] = [];
  for (const record of documents) {
    const key = pathKey(record.path);
    if (excluded.some((e) => within(key, e))) continue;
    const index = innermost(key, folders);
    if (index < 0 && hidden.some((h) => within(key, h))) continue;
    const folder = index < 0 ? null : scope.folders[index].path;
    const name = fileName(record.path);
    const parent = parentOf(record.path);
    const subfolder =
      folder === null || pathKey(parent) === folders[index]
        ? ""
        : parent.slice(folder.replace(/\\+$/, "").length + 1);
    rows.push({
      record,
      key,
      name,
      search: `${name}\n${record.path}`.normalize("NFC").toLowerCase(),
      folder,
      subfolder,
    });
  }
  return rows;
}

/** A group of the list: one subfolder of a watched folder (or the folder itself). */
export interface Group {
  id: string;
  subfolder: string;
  rows: Row[];
}

/** The groups of one watched folder, or of the documents outside every folder. */
export interface Section {
  folder: string | null;
  groups: Group[];
}

/**
 * Groups by watched folder in the order of `get_scope`, inside by subfolder; subfolders
 * and documents ordered by key. Documents outside every watched folder form the last
 * section, one group.
 */
export function sectionsOf(rows: Row[], scope: LibraryScope): Section[] {
  const byFolder = new Map<string | null, Map<string, Row[]>>();
  for (const row of rows) {
    let groups = byFolder.get(row.folder);
    if (!groups) byFolder.set(row.folder, (groups = new Map()));
    const sub = row.folder === null ? "" : row.subfolder;
    const group = groups.get(sub);
    if (group) group.push(row);
    else groups.set(sub, [row]);
  }
  const order = [...scope.folders.map((f) => f.path as string | null), null];
  const sections: Section[] = [];
  for (const folder of order) {
    const groups = byFolder.get(folder);
    if (!groups) continue;
    const subs = [...groups.keys()].sort((a, b) => compareKeys(pathKey(a), pathKey(b)));
    sections.push({
      folder,
      groups: subs.map((sub) => ({
        id: `${folder ?? ""}|${sub}`,
        subfolder: sub,
        rows: groups.get(sub)!.sort((a, b) => compareKeys(a.key, b.key)),
      })),
    });
  }
  return sections;
}

/** Documents in a watched folder, nested folders included (its card's count). */
export function countIn(rows: Row[], folder: string): number {
  const key = pathKey(folder);
  return rows.filter((row) => within(row.key, key)).length;
}

/**
 * Documents that disappear when `folder` is deregistered: those in it that no other
 * watched folder contains (contract `Settings::remove_folder`).
 */
export function removedWith(rows: Row[], scope: LibraryScope, folder: string): number {
  const key = pathKey(folder);
  const others = folderKeys(scope).filter((f) => f !== key);
  return rows.filter((row) => within(row.key, key) && !others.some((o) => within(row.key, o)))
    .length;
}

/** What "Ausschließen" excludes: a file, or a subfolder with the number of its documents. */
export interface ExcludeTarget {
  path: string;
  name: string;
  /** `null` for a file, the number of documents for a subfolder. */
  count: number | null;
}

/** The subfolder of a document that "Unterordner … ausschließen" excludes, `null` if none. */
export function subfolderOf(row: Row): { path: string; name: string } | null {
  if (row.folder === null || row.subfolder === "") return null;
  const path = parentOf(row.record.path);
  return { path, name: fileName(path) };
}

/** The error kinds that can stand at a file, a folder or a download. */
export const ERROR_KINDS: readonly ErrorKind[] = [
  "cancelled",
  "not_found",
  "unsupported_format",
  "invalid_input",
  "parse",
  "chunk",
  "model",
  "embedding_mismatch",
  "index",
  "network",
  "storage_full",
  "checksum_mismatch",
  "model_missing",
  "generator",
  "store",
  "resource_busy",
  "config",
  "io",
];
