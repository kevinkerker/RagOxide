// State of ui/settings that outlives its components, so leaving the setup or the settings
// and coming back shows the same (L22, L23, L25, L28): which way last provided a level
// (download or offline package, for the text after a damaged file, ADR 0167), the run of
// "Offline-Paket wählen" per place, and the own integrity check. No event subscriptions
// here; the components subscribe and end them when they go (L03).
import {
  backend,
  isApiError,
  isCancelled,
  newOperationId,
  type AnswerLevel,
  type ApiError,
  type OperationId,
} from "$api";
import { setup } from "$shell";

/** How package L last started providing a level. */
export type Way = "download" | "package";

/** The places that offer "Offline-Paket wählen …": step 2 of the setup, "Erweitert". */
export type Place = "setup" | "settings";

/** A run of "Offline-Paket wählen …" at one place. */
export type PackageRun =
  | { phase: "checking" }
  | { phase: "asking"; folder: string; complete: AnswerLevel[] }
  | { phase: "running"; folder: string; levels: AnswerLevel[] }
  | { phase: "done"; folder: string; levels: AnswerLevel[]; taken: AnswerLevel[] }
  | {
      phase: "failed";
      folder: string;
      levels: AnswerLevel[];
      taken: AnswerLevel[];
      level: AnswerLevel | null;
      error: ApiError;
    }
  | { phase: "pickFailed"; error: ApiError };

/** Result of "Integrität prüfen". */
export type IntegrityOutcome =
  | { type: "done"; checked: number; reread: number }
  | { type: "cancelled" }
  | { type: "failed"; error: ApiError };

let ways = $state<Partial<Record<AnswerLevel, Way>>>({});
let runs = $state<Partial<Record<Place, PackageRun>>>({});
let integrityOp = $state<OperationId | null>(null);
let integrityOutcome = $state<IntegrityOutcome | null>(null);

function asApiError(error: unknown): ApiError {
  return isApiError(error) ? error : { kind: "io", message: String(error) };
}

/** The way package L last provided `level`; a download unless it took a package. */
export function wayOf(level: AnswerLevel): Way {
  return ways[level] ?? "download";
}

/**
 * "… herunterladen", "Fortsetzen", "Neu laden", "Aus dem Netz laden": downloads the base
 * equipment through the shell. A second call while it loads joins the running download
 * (`setup.provide`), so a double click starts it once. A failure stays at the level
 * (`setup.level("fast").error`) and is shown there.
 */
export async function download(): Promise<void> {
  ways = { ...ways, fast: "download" };
  // A question about an incomplete package is answered by downloading instead.
  runs = Object.fromEntries(Object.entries(runs).filter(([, run]) => run?.phase !== "asking"));
  try {
    await setup.provide(null);
  } catch {
    // Shown from setup.level("fast").error.
  }
}

/**
 * The user agreed to provide the base equipment, or it is there: its download runs, is
 * paused, failed, or the base equipment is ready. The setup then shows step 3 next to
 * the download (definition "Schritte der Einrichtung").
 */
export function consentGiven(): boolean {
  const fast = setup.level("fast");
  return !!fast && (fast.downloading || fast.paused !== null || fast.error !== null || fast.ready);
}

/** The run of "Offline-Paket wählen …" at `place`, `null` before the first one. */
export function packageRun(place: Place): PackageRun | null {
  return runs[place] ?? null;
}

/** `true` while a package is being checked or taken over at `place`. */
export function packageBusy(place: Place): boolean {
  const phase = runs[place]?.phase;
  return phase === "checking" || phase === "running";
}

function setRun(place: Place, run: PackageRun | undefined): void {
  runs = { ...runs, [place]: run };
}

/**
 * "Offline-Paket wählen …" (L23, ADR 0181, 0184): the folder dialog for
 * `offline_package`, then the levels complete in the package. If the base equipment is
 * ready, the package is taken over at once; if it lies complete in the package, too. If
 * not, nothing loads without consent: the run asks first (`downloadMissing`). A closed
 * dialog changes nothing.
 */
export async function choosePackage(place: Place): Promise<void> {
  if (packageBusy(place)) return;
  const before = runs[place];
  setRun(place, { phase: "checking" });
  let folder: string | null;
  let complete: AnswerLevel[];
  try {
    folder = await backend.api.pick_folder({ purpose: "offline_package", start: null });
    if (folder === null) {
      setRun(place, before);
      return;
    }
    complete = await backend.api.offline_package_levels({ path: folder });
  } catch (error) {
    setRun(place, { phase: "pickFailed", error: asApiError(error) });
    return;
  }
  if (!complete.includes("fast") && !setup.level("fast")?.ready) {
    setRun(place, { phase: "asking", folder, complete });
    return;
  }
  await take(place, folder, complete, false);
}

/** "Herunterladen" after the question: the base equipment from the package, the rest loaded. */
export async function downloadMissing(place: Place): Promise<void> {
  const run = runs[place];
  if (run?.phase !== "asking") return;
  await take(place, run.folder, run.complete, true);
}

function readyOf(levels: AnswerLevel[]): AnswerLevel[] {
  return levels.filter((level) => setup.level(level)?.ready === true);
}

async function take(
  place: Place,
  folder: string,
  complete: AnswerLevel[],
  missing: boolean,
): Promise<void> {
  const levels: AnswerLevel[] = missing
    ? ["fast", ...complete.filter((level) => level !== "fast")]
    : complete;
  setRun(place, { phase: "running", folder, levels });
  // A level that is downloading would keep its download and ignore the folder
  // (`setup.provide` returns the running one); stop it, the copy continues its part.
  for (const level of levels) {
    if (setup.level(level)?.downloading) await setup.cancelProvide(level);
  }
  ways = { ...ways, ...Object.fromEntries(levels.map((level) => [level, "package"])) };
  try {
    if (missing) await setup.provideFromPackage(folder, { downloadMissing: true });
    else await setup.provideFromPackage(folder);
    setRun(place, { phase: "done", folder, levels, taken: readyOf(levels) });
  } catch (error) {
    const level = levels.find((l) => setup.level(l)?.error) ?? null;
    setRun(place, {
      phase: "failed",
      folder,
      levels,
      taken: readyOf(levels),
      level,
      error: (level && setup.level(level)?.error) || asApiError(error),
    });
  }
}

/** "Integrität prüfen" (L28): the own `sync` with `full`, its operation and outcome. */
export const integrity = {
  /** The operation of the running check, `null` if none runs. */
  get op(): OperationId | null {
    return integrityOp;
  },
  get outcome(): IntegrityOutcome | null {
    return integrityOutcome;
  },
  /** Starts the check; while one runs, nothing (a double click starts it once). */
  async start(): Promise<void> {
    if (integrityOp !== null) return;
    const op = newOperationId();
    integrityOp = op;
    integrityOutcome = null;
    try {
      const results = await backend.api.sync({ op, mode: "full" });
      integrityOutcome = {
        type: "done",
        checked: results.length,
        reread: results.filter((r) => r.status.type === "indexed").length,
      };
    } catch (error) {
      integrityOutcome = isCancelled(error)
        ? { type: "cancelled" }
        : { type: "failed", error: asApiError(error) };
    } finally {
      integrityOp = null;
    }
  },
  /** "Abbrechen": cancels the own check; it then ends as cancelled, not as an error. */
  async cancel(): Promise<void> {
    if (integrityOp !== null) await backend.api.cancel({ op: integrityOp }).catch(() => {});
  },
};

/** For tests: forgets ways, package runs and the integrity check. */
export function resetSettingsFlow(): void {
  ways = {};
  runs = {};
  integrityOp = null;
  integrityOutcome = null;
}
