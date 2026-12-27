// The share of a synchronisation that is done and the time it still takes (ADR 0328): pure
// functions without state of their own; ingest.svelte.ts holds the state.
//
// Work is measured in bytes of the files (`IngestEvent.size_bytes`): pages count only
// within a file. A file is done to the share of its stage: reading takes PARSE_SHARE of
// it, by pages where the parser reports them; embedding the rest, by chunks. Files that
// never reached a running stage in this run (unchanged by size and time, removed) carry
// no work. The time left comes from the throughput in bytes per second, smoothed
// exponentially over about SMOOTHING_SECONDS, and only once MIN_OBSERVATION_MS of
// reading without pause lie behind it.
import type { FileStatus } from "$api";

/** Share of a file's work that reading takes; embedding takes the rest. */
export const PARSE_SHARE = 0.9;
/** Time constant of the smoothing of the throughput. */
export const SMOOTHING_SECONDS = 60;
/** Least time of reading (pauses not counted) before a time left is shown. */
export const MIN_OBSERVATION_MS = 20_000;
/** Least time between two samples of the throughput. */
export const SAMPLE_MS = 1_000;

/** How much of one file is done, 0 to 1, by its last state. */
export function fractionOf(status: FileStatus): number {
  const part = (progress: { done: number; total: number } | null) =>
    progress && progress.total > 0 ? Math.min(progress.done / progress.total, 1) : 0;
  switch (status.type) {
    case "queued":
      return 0;
    case "parsing":
      return PARSE_SHARE * part(status.progress);
    case "chunking":
      return PARSE_SHARE;
    case "embedding":
      return PARSE_SHARE + (1 - PARSE_SHARE) * part(status.progress);
    case "indexing":
      return 0.99;
    default:
      return 1;
  }
}

/** One file of a run for the share: its size (`null` unknown) and how much is done. */
export interface WorkItem {
  sizeBytes: number | null;
  fraction: number;
}

/**
 * Work in all and done, in bytes. A file of unknown size counts as the mean of the known
 * sizes (1 byte if none is known), so it still counts.
 */
export function workOf(items: readonly WorkItem[]): { total: number; done: number } {
  const known = items.filter((i) => i.sizeBytes !== null && i.sizeBytes > 0);
  const fallback =
    known.length > 0 ? known.reduce((n, i) => n + i.sizeBytes!, 0) / known.length : 1;
  let total = 0;
  let done = 0;
  for (const item of items) {
    const weight = item.sizeBytes !== null && item.sizeBytes > 0 ? item.sizeBytes : fallback;
    total += weight;
    done += weight * Math.min(Math.max(item.fraction, 0), 1);
  }
  return { total, done };
}

/** Whole percent done, never 100 before all is done; `null` without work. */
export function percentOf(work: { total: number; done: number }): number | null {
  if (work.total <= 0) return null;
  const percent = Math.floor((work.done / work.total) * 100);
  return work.done >= work.total ? 100 : Math.min(percent, 99);
}

/** State of the throughput estimate. */
export interface Throughput {
  /** Last sample: time (ms) and work done (bytes). */
  last: { at: number; done: number } | null;
  /** Smoothed bytes per millisecond, `null` before the second sample. */
  rate: number | null;
  /** Reading time observed so far, pauses not counted. */
  observedMs: number;
}

export const NO_THROUGHPUT: Throughput = { last: null, rate: null, observedMs: 0 };

/**
 * The estimate after a sample of `done` bytes at `at` ms. `paused`: the run waits (ADR
 * 0326, 0327); the time of the pause neither counts nor lowers the rate. Samples closer
 * than SAMPLE_MS to the last one are skipped. Less work done than before (a file
 * started again) starts the estimate anew from this sample, keeping the rate.
 */
export function sample(state: Throughput, at: number, done: number, paused: boolean): Throughput {
  if (paused) return { ...state, last: null };
  if (state.last === null || done < state.last.done) {
    return { ...state, last: { at, done } };
  }
  const dt = at - state.last.at;
  if (dt < SAMPLE_MS) return state;
  const instant = (done - state.last.done) / dt;
  const alpha = 1 - Math.exp(-dt / (SMOOTHING_SECONDS * 1000));
  const rate = state.rate === null ? instant : state.rate + alpha * (instant - state.rate);
  return { last: { at, done }, rate, observedMs: state.observedMs + dt };
}

/** Seconds still to go for `remaining` bytes, `null` while there are too few data. */
export function remainingSeconds(state: Throughput, remaining: number): number | null {
  if (state.observedMs < MIN_OBSERVATION_MS || state.rate === null || state.rate <= 0) {
    return null;
  }
  return Math.max(remaining, 0) / state.rate / 1000;
}

/** A time left rounded calmly: what the line says after „noch etwa“. */
export type Remaining =
  | { kind: "underMinute" }
  | { kind: "minutes"; minutes: number }
  | { kind: "hoursMinutes"; hours: number; minutes: number }
  | { kind: "hours"; hours: number };

export function roundRemaining(seconds: number): Remaining {
  const minutes = seconds / 60;
  if (minutes < 1) return { kind: "underMinute" };
  if (minutes < 15) return { kind: "minutes", minutes: Math.round(minutes) };
  if (minutes < 57.5) return { kind: "minutes", minutes: Math.round(minutes / 5) * 5 };
  if (minutes < 600) {
    const tens = Math.round(minutes / 10);
    const hours = Math.floor(tens / 6);
    const rest = (tens % 6) * 10;
    return rest === 0 ? { kind: "hours", hours } : { kind: "hoursMinutes", hours, minutes: rest };
  }
  return { kind: "hours", hours: Math.round(minutes / 60) };
}
