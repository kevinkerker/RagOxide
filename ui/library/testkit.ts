// Helpers for the component tests of the library (only test files import it): a fresh
// mock backend with the shell reset and listening, spies on commands, waiting for the
// effects of a click without fixed short waits.
import { configure } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, vi } from "vitest";
import {
  createMockBackend,
  useBackend,
  type Api,
  type CommandName,
  type MockBackend,
  type MockOptions,
} from "$api";
import { i18n, libraryStatus, resetShell, setup, startStatus } from "$shell";

// Upper bounds for waiting under load (the whole suite runs in parallel), not fixed waits.
configure({ asyncUtilTimeout: 10_000 });
vi.setConfig({ testTimeout: 60_000 });

let stop: (() => void) | null = null;
let current: MockBackend | null = null;

/** Waits until the folder watcher and every synchronisation of the test have ended. */
export async function quiet(): Promise<void> {
  await current?.whenIdle();
  await vi.waitFor(
    () => {
      if (libraryStatus.ingest !== null) throw new Error("still reading");
    },
    { timeout: 30_000, interval: 10 },
  );
}

afterEach(quiet);

/** Resets the shell, starts a mock backend and the shell's listening. */
export async function fresh(options: MockOptions = {}): Promise<MockBackend> {
  stop?.();
  stop = null;
  localStorage.clear();
  localStorage.setItem("ragoxide.setup-completed", "true");
  i18n.language = options.language ?? "de";
  resetShell();
  const mock = createMockBackend({ tickMs: 0, ...options });
  current = mock;
  useBackend(mock);
  stop = await startStatus();
  await setup.refresh();
  return mock;
}

/** Calls of the spied commands, by name, with their arguments. */
export type Calls = Partial<Record<CommandName, unknown[]>>;

/** Uses `mock` with commands replaced where `replace` says, recording every call. */
export function spied(mock: MockBackend, replace: Partial<Api> = {}): Calls {
  const calls: Calls = {};
  const api = Object.fromEntries(
    (Object.keys(mock.api) as CommandName[]).map((name) => {
      const own = (replace[name] ?? mock.api[name]) as (...args: unknown[]) => Promise<unknown>;
      const wrapped = (...args: unknown[]) => {
        (calls[name] ??= []).push(args[0]);
        return own(...args);
      };
      return [name, wrapped];
    }),
  ) as unknown as Api;
  useBackend({ ...mock, api });
  return calls;
}

/** Lets promises, timers of 0 ms and Svelte's updates run. */
export async function settle(rounds = 5): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await new Promise((resolve) => setTimeout(resolve, 0));
    await tick();
  }
}
