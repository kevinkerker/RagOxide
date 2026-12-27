// What the shell knows about the files of the running synchronisations (ADR 0328): the
// last stage of every file in progress with its amount and whether it waits, and the
// share of the work done with the time left. It lives as long as the shell, so a change
// of view loses nothing, and it starts from `get_ingest_progress`, so a web view loaded
// during a run (or the library opened late) shows the stage, not „wartet“.
// status.svelte.ts feeds it with `ingest_progress` and `ingest_finished`.
import { backend, type FileStatus, type IngestProgress, type IngestWait } from "$api";
import {
  fractionOf,
  NO_THROUGHPUT,
  percentOf,
  remainingSeconds,
  sample,
  workOf,
  type Throughput,
  type WorkItem,
} from "./ingest";

/** The last state of one file in progress. */
export interface FileProgress {
  path: string;
  status: FileStatus;
  waiting: IngestWait | null;
}

/** The line „n von m Dateien · x % · noch etwa …“ of the running synchronisations. */
export interface OverallProgress {
  /** Whole percent of the work done, `null` without work to weigh. */
  percent: number | null;
  /** Seconds still to go, `null` while there are too few data or during a pause. */
  remainingSeconds: number | null;
  /** Set while a file waits for the pause of ADR 0326/0327. */
  waiting: IngestWait | null;
}

/** Key of a file path: NFC and lower case, like the library's comparison of paths. */
export function fileKey(path: string): string {
  return path.normalize("NFC").toLowerCase();
}

/** Run key: the operation, `""` for the folder watcher. */
const runOf = (op: string | null) => op ?? "";

// Updated at every event; the reactive copy follows in batches (a run over thousands of
// files does not rebuild the library per event).
let filesNow: Record<string, FileProgress & { run: string }> = {};
/** Per run: the files that reached a running stage in it, with size and share done. */
let workNow: Record<string, Record<string, WorkItem>> = {};
/** Per run: every file it reported, with whether it reached its terminal state. */
let membersNow: Record<string, Record<string, boolean>> = {};
let throughput: Throughput = NO_THROUGHPUT;
let clock: () => number = () => Date.now();

let files = $state.raw<Readonly<Record<string, FileProgress>>>({});
let members = $state.raw<Readonly<Record<string, boolean>>>({});
let overall = $state.raw<OverallProgress>({ percent: null, remainingSeconds: null, waiting: null });
let flushTimer: ReturnType<typeof setTimeout> | undefined;
/** Files reported by an event since start, so a late `get_ingest_progress` adds only the others. */
let reported: Record<string, true> = {};

function compute(): OverallProgress {
  const items = Object.values(workNow).flatMap((run) => Object.values(run));
  const work = workOf(items);
  const waiting = Object.values(filesNow).find((f) => f.waiting !== null)?.waiting ?? null;
  throughput = sample(throughput, clock(), work.done, waiting !== null);
  return {
    percent: percentOf(work),
    remainingSeconds:
      waiting === null ? remainingSeconds(throughput, work.total - work.done) : null,
    waiting,
  };
}

function flush(): void {
  flushTimer = undefined;
  files = Object.fromEntries(
    Object.entries(filesNow).map(([key, { path, status, waiting }]) => [
      key,
      { path, status, waiting },
    ]),
  );
  members = Object.assign({}, ...Object.values(membersNow));
  overall = compute();
}

function flushLater(): void {
  flushTimer ??= setTimeout(flush, 50);
}

function apply({ op, event, waiting }: IngestProgress): void {
  const key = fileKey(event.path);
  const run = runOf(op);
  const terminal = ["indexed", "unchanged", "removed", "failed"].includes(event.status.type);
  const work = (workNow[run] ??= {});
  (membersNow[run] ??= {})[key] = terminal;
  if (terminal) {
    delete filesNow[key];
    // Unchanged or removed: no work was done on it (in a full run at most its hash).
    if (event.status.type === "unchanged" || event.status.type === "removed") delete work[key];
    else if (work[key]) work[key] = { sizeBytes: work[key].sizeBytes, fraction: 1 };
  } else {
    filesNow[key] = { path: event.path, status: event.status, waiting, run };
    work[key] = { sizeBytes: event.size_bytes, fraction: fractionOf(event.status) };
  }
}

/** status.svelte.ts: an `ingest_progress` event. */
export function recordIngestProgress(progress: IngestProgress): void {
  reported[fileKey(progress.event.path)] = true;
  apply(progress);
  flushLater();
}

/** status.svelte.ts: a run ended (`ingest_finished`); its files and work leave. */
export function endIngestRun(op: string | null): void {
  const run = runOf(op);
  for (const [key, file] of Object.entries(filesNow)) {
    if (file.run === run) delete filesNow[key];
  }
  delete workNow[run];
  delete membersNow[run];
  if (Object.keys(workNow).length === 0) throughput = NO_THROUGHPUT;
  clearTimeout(flushTimer);
  flush();
}

/**
 * status.svelte.ts at start: the files in progress as the backend keeps them. Files an
 * event already reported keep that newer state.
 */
export async function loadIngestProgress(): Promise<IngestProgress[]> {
  const list = await backend.api.get_ingest_progress();
  const fresh = list.filter((progress) => !Object.hasOwn(reported, fileKey(progress.event.path)));
  for (const progress of fresh) apply(progress);
  clearTimeout(flushTimer);
  flush();
  return fresh;
}

/** Stage, amount and waiting of the files in progress, and the line of the whole run. */
export const ingestProgress = {
  /** The last state of the file with key `key` (see `fileKey`), if it is in progress. */
  of(key: string): FileProgress | undefined {
    return Object.hasOwn(files, key) ? files[key] : undefined;
  },
  /** All files in progress by key. */
  get files(): Readonly<Record<string, FileProgress>> {
    return files;
  },
  /** Every file of the running synchronisations by key, `true` once it is done. */
  get members(): Readonly<Record<string, boolean>> {
    return members;
  },
  /** Share done, time left and pause of the running synchronisations. */
  get overall(): OverallProgress {
    return overall;
  },
};

/** For tests: the clock of the throughput (ms). */
export function setIngestClock(now: () => number): void {
  clock = now;
}

/** Forgets everything, for tests. */
export function resetIngest(): void {
  clearTimeout(flushTimer);
  flushTimer = undefined;
  filesNow = {};
  workNow = {};
  membersNow = {};
  throughput = NO_THROUGHPUT;
  reported = {};
  clock = () => Date.now();
  files = {};
  members = {};
  overall = { percent: null, remainingSeconds: null, waiting: null };
}
