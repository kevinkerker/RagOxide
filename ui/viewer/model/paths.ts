// Whether a document lies in a folder that is not reachable (F-M12): compared by whole
// path parts, ignoring case, in Unicode NFC; `\` and `/` both separate.

function parts(path: string): string[] {
  return path
    .normalize("NFC")
    .toLocaleLowerCase("und")
    .split(/[\\/]+/)
    .filter((part) => part !== "");
}

/** Whether `path` is `folder` or lies below it. */
export function within(path: string, folder: string): boolean {
  const inner = parts(path);
  const outer = parts(folder);
  return (
    outer.length > 0 && outer.length <= inner.length && outer.every((part, i) => part === inner[i])
  );
}

/** The first of `folders` that holds `path`, `null` if none. */
export function folderOf(path: string, folders: readonly string[]): string | null {
  return folders.find((folder) => within(path, folder)) ?? null;
}
