import { describe, expect, it } from "vitest";
import { openPicture, openStart, openStep, type OpenEvent, type OpenPhase, type OpenState } from "./openState";

// #87, third showcase recording: Edit layout flashed dark and white frames and snapped the held preview from its own size
// to Fit. The opening is a state machine that only moves forward, and every phase has a painted picture to show.

const FACTS: OpenEvent[] = [{ type: "settled" }, { type: "heldPainted" }, { type: "pagePainted" }];
const RANK: Record<OpenPhase, number> = { staged: 0, held: 1, ready: 2 };

/** Every order of `xs`. */
function orders<T>(xs: T[]): T[][] {
  if (xs.length <= 1) return [xs];
  return xs.flatMap((x, i) => orders([...xs.slice(0, i), ...xs.slice(i + 1)]).map((rest) => [x, ...rest]));
}

/** The states after each event, from the start. */
function run(hasHeld: boolean, events: OpenEvent[]): OpenState[] {
  const out = [openStart(hasHeld)];
  for (const e of events) out.push(openStep(out[out.length - 1]!, e));
  return out;
}

describe("Edit layout opening", () => {
  it("starts on the Sheet preview", () => {
    expect(openPicture(openStart(true))).toBe("preview");
    expect(openPicture(openStart(false))).toBe("preview");
  });

  it("goes staged → held → ready when the held picture paints first, and never shows an unpainted picture", () => {
    const states = run(true, [{ type: "heldPainted" }, { type: "settled" }, { type: "pagePainted" }]);
    expect(states.map((s) => s.phase)).toEqual(["staged", "staged", "held", "ready"]);
    expect(states.map(openPicture)).toEqual(["preview", "preview", "held", "page"]);
  });

  it("goes straight to the page when it paints before the held picture", () => {
    const states = run(true, [{ type: "settled" }, { type: "pagePainted" }, { type: "heldPainted" }]);
    expect(states.map((s) => s.phase)).toEqual(["staged", "staged", "ready", "ready"]);
  });

  for (const hasHeld of [true, false]) {
    it(`in every order of events (${hasHeld ? "a preview to hold" : "no preview"}), only moves forward, never blank, ends ready`, () => {
      for (const order of orders(FACTS)) {
        const states = run(hasHeld, order);
        for (let i = 1; i < states.length; i++) expect(RANK[states[i]!.phase]).toBeGreaterThanOrEqual(RANK[states[i - 1]!.phase]);
        for (const s of states) {
          // The held picture shows only painted at its final place (Fit), the page only painted at its place.
          if (s.phase === "held") expect(s.hasHeld && s.heldPainted && s.settled).toBe(true);
          if (s.phase === "ready") expect(s.pagePainted && s.settled).toBe(true);
          // Before the page's place is final nothing of the editor shows.
          if (!s.settled) expect(openPicture(s)).toBe("preview");
        }
        expect(states[states.length - 1]!.phase).toBe("ready");
        if (!hasHeld) expect(states.some((s) => s.phase === "held")).toBe(false);
      }
    });
  }

  it("does not show the held picture before the page's place is final", () => {
    const s = run(true, [{ type: "heldPainted" }]).pop()!;
    expect(s.phase).toBe("staged");
  });

  it("shows the editor as it is when there is nothing to paint", () => {
    expect(openStep(openStart(true), { type: "nothing" }).phase).toBe("ready");
  });

  it("has a time limit per phase: a painted held picture first, then the page", () => {
    const heldOnly = run(true, [{ type: "heldPainted" }, { type: "timeout" }]);
    expect(heldOnly.map((s) => s.phase)).toEqual(["staged", "staged", "held"]);
    expect(openStep(heldOnly[2]!, { type: "timeout" }).phase).toBe("ready");
    expect(openStep(openStart(true), { type: "timeout" }).phase).toBe("ready");
    const ready = run(true, [{ type: "settled" }, { type: "pagePainted" }]).pop()!;
    expect(openStep(ready, { type: "timeout" })).toBe(ready);
  });

  it("never changes a state in place", () => {
    const s = openStart(true);
    const copy = { ...s };
    for (const e of FACTS) openStep(s, e);
    expect(s).toEqual(copy);
  });
});
