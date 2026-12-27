// The share done and the time left of a synchronisation (ADR 0328): the pure rules of
// ingest.ts and the state of ingest.svelte.ts with a clock of the test.
import { afterEach, expect, test } from "vitest";
import type { FileStatus, IngestProgress } from "$api";
import {
  fractionOf,
  MIN_OBSERVATION_MS,
  NO_THROUGHPUT,
  PARSE_SHARE,
  percentOf,
  remainingSeconds,
  roundRemaining,
  sample,
  workOf,
} from "./ingest";
import {
  endIngestRun,
  fileKey,
  ingestProgress,
  recordIngestProgress,
  resetIngest,
  setIngestClock,
} from "./ingest.svelte";

afterEach(resetIngest);

const pages = (done: number, total: number): FileStatus => ({
  type: "parsing",
  progress: { done, total, unit: "pages" },
});

test("a file is done to the share of its stage: reading by pages, embedding by chunks", () => {
  expect(fractionOf({ type: "queued" })).toBe(0);
  expect(fractionOf({ type: "parsing", progress: null })).toBe(0);
  expect(fractionOf(pages(50, 100))).toBeCloseTo(PARSE_SHARE / 2);
  expect(fractionOf({ type: "chunking", progress: null })).toBe(PARSE_SHARE);
  expect(
    fractionOf({ type: "embedding", progress: { done: 1, total: 4, unit: "chunks" } }),
  ).toBeCloseTo(PARSE_SHARE + (1 - PARSE_SHARE) / 4);
  expect(fractionOf({ type: "indexing", progress: null })).toBeLessThan(1);
  expect(fractionOf({ type: "failed", kind: "parse", message: "x" })).toBe(1);
});

test("the share weighs files by size; an unknown size counts as the mean of the known", () => {
  // A large PDF half read, a small file done: the large one decides.
  const work = workOf([
    { sizeBytes: 900, fraction: 0.5 },
    { sizeBytes: 100, fraction: 1 },
  ]);
  expect(work).toEqual({ total: 1000, done: 550 });
  expect(percentOf(work)).toBe(55);
  expect(
    workOf([
      { sizeBytes: 100, fraction: 1 },
      { sizeBytes: 300, fraction: 0 },
      { sizeBytes: null, fraction: 0 },
    ]).total,
  ).toBe(600);
  expect(workOf([{ sizeBytes: null, fraction: 0.5 }])).toEqual({ total: 1, done: 0.5 });
  // Whole percent, rounded down; 100 only when all is done; none without work.
  expect(percentOf({ total: 1000, done: 999.9 })).toBe(99);
  expect(percentOf({ total: 1000, done: 1000 })).toBe(100);
  expect(percentOf({ total: 0, done: 0 })).toBeNull();
});

test("the time left comes only after 20 s of reading and follows the throughput calmly", () => {
  let state = NO_THROUGHPUT;
  // 1,000 bytes a second.
  for (let s = 0; s <= 19; s++) state = sample(state, s * 1000, s * 1000, false);
  expect(state.observedMs).toBe(19_000);
  expect(remainingSeconds(state, 60_000)).toBeNull();
  state = sample(state, 20_000, 20_000, false);
  expect(state.observedMs).toBe(MIN_OBSERVATION_MS);
  expect(remainingSeconds(state, 60_000)).toBeCloseTo(60);
  // Samples closer than a second are skipped.
  expect(sample(state, 20_500, 99_000, false)).toBe(state);
  // One second three times as fast moves the rate only a little.
  const burst = sample(state, 21_000, 23_000, false);
  const left = remainingSeconds(burst, 60_000)!;
  expect(left).toBeLessThan(60);
  expect(left).toBeGreaterThan(55);
  // Nothing done: no time left to tell.
  expect(remainingSeconds(sample(NO_THROUGHPUT, 0, 0, false), 10)).toBeNull();
});

test("a pause neither counts as reading time nor lowers the throughput", () => {
  let state = NO_THROUGHPUT;
  for (let s = 0; s <= 30; s++) state = sample(state, s * 1000, s * 1000, false);
  const before = state.rate;
  // Ten minutes of pause, nothing done.
  for (let s = 31; s <= 630; s += 30) state = sample(state, s * 1000, 30_000, true);
  // Going on: the first sample after the pause only starts again.
  state = sample(state, 631_000, 30_000, false);
  expect(state.rate).toBe(before);
  state = sample(state, 632_000, 31_000, false);
  expect(state.observedMs).toBe(31_000);
  expect(state.rate).toBeCloseTo(1);
});

test("the time left is rounded calmly", () => {
  expect(roundRemaining(30)).toEqual({ kind: "underMinute" });
  expect(roundRemaining(7 * 60 + 20)).toEqual({ kind: "minutes", minutes: 7 });
  expect(roundRemaining(23 * 60)).toEqual({ kind: "minutes", minutes: 25 });
  expect(roundRemaining(58 * 60)).toEqual({ kind: "hours", hours: 1 });
  expect(roundRemaining(83 * 60)).toEqual({ kind: "hoursMinutes", hours: 1, minutes: 20 });
  expect(roundRemaining(2 * 3600 + 100)).toEqual({ kind: "hours", hours: 2 });
  expect(roundRemaining(14.6 * 3600)).toEqual({ kind: "hours", hours: 15 });
});

function event(
  name: string,
  status: FileStatus,
  size: number | null,
  op: string | null = null,
  waiting: IngestProgress["waiting"] = null,
): IngestProgress {
  return {
    op,
    event: { path: `C:\\Ablage\\${name}`, status, completed: 0, total: 2, size_bytes: size },
    waiting,
  };
}

async function flushed() {
  await new Promise((resolve) => setTimeout(resolve, 60));
}

test("the shell keeps the last state per file and the share of the run with its time left", async () => {
  let now = 0;
  setIngestClock(() => now);
  recordIngestProgress(event("gross.pdf", { type: "queued" }, 9_000));
  recordIngestProgress(event("klein.md", { type: "queued" }, 1_000));
  await flushed();
  expect(ingestProgress.overall).toEqual({ percent: 0, remainingSeconds: null, waiting: null });
  // The large file reads 1 % of its pages a second.
  for (let s = 1; s <= 25; s++) {
    now = s * 1000;
    recordIngestProgress(event("gross.pdf", pages(s, 100), 9_000));
    await flushed();
  }
  expect(ingestProgress.of(fileKey("C:\\Ablage\\GROSS.PDF"))?.status).toEqual(pages(25, 100));
  const overall = ingestProgress.overall;
  // 9,000 × 0.9 × 25 % of 10,000 bytes.
  expect(overall.percent).toBe(20);
  // About 81 bytes a second, 7,975 bytes left.
  expect(overall.remainingSeconds).toBeGreaterThan(90);
  expect(overall.remainingSeconds).toBeLessThan(110);
  // Done: its share stays, its state goes.
  recordIngestProgress(
    event("klein.md", { type: "indexed", document_id: "doc-klein", chunks: 1 }, 1_000),
  );
  await flushed();
  expect(ingestProgress.of(fileKey("C:\\Ablage\\klein.md"))).toBeUndefined();
  expect(ingestProgress.members[fileKey("C:\\Ablage\\klein.md")]).toBe(true);
  expect(ingestProgress.overall.percent).toBe(30);
  // A pause: the reason, no time left.
  recordIngestProgress(event("gross.pdf", pages(25, 100), 9_000, null, "thorough"));
  await flushed();
  expect(ingestProgress.overall.waiting).toBe("thorough");
  expect(ingestProgress.overall.remainingSeconds).toBeNull();
  // The run ends: nothing is left.
  endIngestRun(null);
  expect(ingestProgress.files).toEqual({});
  expect(ingestProgress.overall).toEqual({
    percent: null,
    remainingSeconds: null,
    waiting: null,
  });
});

test("a run that ends takes only its own files", async () => {
  recordIngestProgress(event("a.pdf", pages(1, 4), 100, null));
  recordIngestProgress(event("b.pdf", pages(2, 4), 100, "sync-1"));
  await flushed();
  endIngestRun("sync-1");
  expect(Object.values(ingestProgress.files).map((f) => f.path)).toEqual(["C:\\Ablage\\a.pdf"]);
});
