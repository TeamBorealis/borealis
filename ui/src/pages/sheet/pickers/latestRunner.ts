/**
 * Runs a slow task for the newest value only (§9.9: the Sheet preview follows the art slider while it is dragged).
 * One run at a time: the first value starts at once, values that arrive during a run replace each other, and the newest
 * starts when the run ends, at least `gapMs` after the previous start. A drag therefore redraws at the renderer's pace
 * (about 25-50 ms a page in release builds) and always ends on the last value.
 */
export interface LatestRunner<T> {
  push(value: T): void;
  /** Drop a waiting value (a run in progress still finishes). */
  cancel(): void;
}

export function latestRunner<T>(task: (value: T) => Promise<unknown>, gapMs: number): LatestRunner<T> {
  let waiting: { value: T } | null = null;
  let running = false;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let lastStart = Number.NEGATIVE_INFINITY;

  const start = () => {
    timer = null;
    if (running || !waiting) return;
    const { value } = waiting;
    waiting = null;
    running = true;
    lastStart = Date.now();
    // The task reports its own errors; a failed run must not stop the next one.
    void task(value).catch(() => undefined).finally(() => {
      running = false;
      schedule();
    });
  };

  const schedule = () => {
    if (running || timer || !waiting) return;
    const wait = lastStart + gapMs - Date.now();
    if (wait <= 0) start();
    else timer = setTimeout(start, wait);
  };

  return {
    push(value) { waiting = { value }; schedule(); },
    cancel() {
      waiting = null;
      if (timer) { clearTimeout(timer); timer = null; }
    },
  };
}
