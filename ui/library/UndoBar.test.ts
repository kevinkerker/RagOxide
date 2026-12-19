// The time of "Rückgängig" (L14, definition "Rückgängig"): ten seconds, longer while the
// pointer or the focus is in the line. With fake timers, no real waiting.
import { fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import UndoBar, { UNDO_MS } from "./UndoBar.svelte";

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

function bar() {
  const onexpire = vi.fn();
  const onundo = vi.fn();
  render(UndoBar, { props: { text: "„notizen.md“ ausgeschlossen.", onexpire, onundo } });
  return {
    onexpire,
    onundo,
    status: screen.getByRole("group", { name: "Ausschluss rückgängig machen" }),
  };
}

test("L14 the line is a named group with the text and „Rückgängig“; it goes after ten seconds", async () => {
  expect(UNDO_MS).toBe(10_000);
  const { onexpire, onundo, status } = bar();
  expect(status.textContent).toContain("„notizen.md“ ausgeschlossen.");
  vi.advanceTimersByTime(9_999);
  expect(onexpire).not.toHaveBeenCalled();
  vi.advanceTimersByTime(1);
  expect(onexpire).toHaveBeenCalledTimes(1);
  await fireEvent.click(screen.getByRole("button", { name: "Rückgängig" }));
  expect(onundo).toHaveBeenCalledTimes(1);
});

test("L14 it stays while the focus is in it, and ten seconds after the focus left", async () => {
  const { onexpire, status } = bar();
  await fireEvent.focusIn(screen.getByRole("button", { name: "Rückgängig" }));
  vi.advanceTimersByTime(60_000);
  expect(onexpire).not.toHaveBeenCalled();
  await fireEvent.focusOut(status, { relatedTarget: document.body });
  vi.advanceTimersByTime(9_000);
  expect(onexpire).not.toHaveBeenCalled();
  vi.advanceTimersByTime(1_000);
  expect(onexpire).toHaveBeenCalledTimes(1);
});

test("L14 it stays while the pointer is over it, and ten seconds after it left", async () => {
  const { onexpire, status } = bar();
  vi.advanceTimersByTime(5_000);
  await fireEvent.pointerEnter(status);
  vi.advanceTimersByTime(60_000);
  expect(onexpire).not.toHaveBeenCalled();
  await fireEvent.pointerLeave(status);
  vi.advanceTimersByTime(9_999);
  expect(onexpire).not.toHaveBeenCalled();
  vi.advanceTimersByTime(1);
  expect(onexpire).toHaveBeenCalledTimes(1);
});

test("L14 moving the focus inside the line does not end it", async () => {
  const { onexpire, status } = bar();
  const button = screen.getByRole("button", { name: "Rückgängig" });
  await fireEvent.focusIn(button);
  await fireEvent.focusOut(status, { relatedTarget: button });
  vi.advanceTimersByTime(60_000);
  expect(onexpire).not.toHaveBeenCalled();
});
