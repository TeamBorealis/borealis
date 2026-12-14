import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { latestRunner } from "./latestRunner";

/** A task whose runs end when the test says so. */
function controlled() {
  const runs: { value: number; done(): void }[] = [];
  const task = vi.fn((value: number) => new Promise<void>((resolve) => { runs.push({ value, done: resolve }); }));
  const finish = async () => { runs.shift()!.done(); await vi.advanceTimersByTimeAsync(0); };
  return { task, runs, finish };
}

describe("latestRunner (art slider preview)", () => {
  beforeEach(() => { vi.useFakeTimers(); });
  afterEach(() => { vi.useRealTimers(); });

  test("starts the first value at once and the newest one when the run ends, dropping those in between", async () => {
    const { task, runs, finish } = controlled();
    const r = latestRunner(task, 0);
    for (const v of [10, 11, 12, 13, 14]) r.push(v);
    expect(task.mock.calls.map((c) => c[0])).toEqual([10]);
    await finish();
    expect(task.mock.calls.map((c) => c[0])).toEqual([10, 14]);
    await finish();
    expect(runs).toHaveLength(0);
    expect(task).toHaveBeenCalledTimes(2);
  });

  test("keeps at least the gap between two starts", async () => {
    const { task, finish } = controlled();
    const r = latestRunner(task, 80);
    r.push(1);
    r.push(2);
    await finish();
    expect(task).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(79);
    expect(task).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(1);
    expect(task.mock.calls.map((c) => c[0])).toEqual([1, 2]);
  });

  test("a failed run does not stop the next, and cancel drops a waiting value", async () => {
    const task = vi.fn((v: number) => (v === 1 ? Promise.reject(new Error("boom")) : Promise.resolve()));
    const r = latestRunner(task, 50);
    r.push(1);
    r.push(2);
    await vi.advanceTimersByTimeAsync(50);
    expect(task.mock.calls.map((c) => c[0])).toEqual([1, 2]);
    r.push(3);
    r.cancel();
    await vi.advanceTimersByTimeAsync(200);
    expect(task).toHaveBeenCalledTimes(2);
  });
});
