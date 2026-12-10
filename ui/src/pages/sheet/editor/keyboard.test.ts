import { describe, expect, test } from "vitest";
import { blockCommand, historyCommand, isTextTarget } from "./keyboard";

describe("block keys (§15)", () => {
  test("arrows move, Shift+arrows resize, Alt+arrows swap", () => {
    expect(blockCommand({ key: "ArrowRight" })).toEqual({ type: "move", dx: 1, dy: 0 });
    expect(blockCommand({ key: "ArrowUp", shiftKey: true })).toEqual({ type: "resize", dx: 0, dy: -1 });
    expect(blockCommand({ key: "ArrowLeft", altKey: true })).toEqual({ type: "swap", dx: -1, dy: 0 });
  });
  test("Delete and Backspace remove; Enter opens options; Escape cancels", () => {
    expect(blockCommand({ key: "Delete" })).toEqual({ type: "remove" });
    expect(blockCommand({ key: "Backspace" })).toEqual({ type: "remove" });
    expect(blockCommand({ key: "Enter" })).toEqual({ type: "options" });
    expect(blockCommand({ key: "Escape" })).toEqual({ type: "cancel" });
    expect(blockCommand({ key: "a" })).toBeNull();
  });
  test("Ctrl/Cmd+Z undoes, with Shift (or Ctrl+Y) redoes", () => {
    expect(historyCommand({ key: "z", ctrlKey: true })).toEqual({ type: "undo" });
    expect(historyCommand({ key: "z", metaKey: true })).toEqual({ type: "undo" });
    expect(historyCommand({ key: "Z", metaKey: true, shiftKey: true })).toEqual({ type: "redo" });
    expect(historyCommand({ key: "y", ctrlKey: true })).toEqual({ type: "redo" });
    expect(historyCommand({ key: "z" })).toBeNull();
  });
  test("text fields keep their own keys", () => {
    expect(isTextTarget(document.createElement("input"))).toBe(true);
    expect(isTextTarget(document.createElement("textarea"))).toBe(true);
    expect(isTextTarget(document.createElement("div"))).toBe(false);
  });
});
