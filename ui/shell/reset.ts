// For tests only (ADR 0148): puts every state module of the shell back to its start, so
// tests of the areas reset the shell through $shell. Language, the chosen backend and
// localStorage stay; the tests set them themselves.
import { resetIngest } from "./ingest.svelte";
import { resetLibrary } from "./library.svelte";
import { resetSetup } from "./setup.svelte";
import { resetStatus } from "./status.svelte";
import { resetWorkspace } from "./workspace.svelte";

/** Resets chat and evidence, setup and downloads (with `paused`), status bar and library. */
export function resetShell(): void {
  resetWorkspace();
  resetSetup();
  resetStatus();
  resetLibrary();
  resetIngest();
}
