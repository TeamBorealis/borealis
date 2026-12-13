import { describe, expect, test } from "vitest";
import type { DesignInfo } from "../../../api/contract";
import { makeLayout, swapOutcome } from "./__fixtures__/layout";
import {
  addedText, cannotText, designText, movedText, refusedGhostText, removedText, removedToast, spoken, swapGhostA, swapGhostB, swappedText,
  swappedToast,
} from "./announce";

describe("live-region wording (§15)", () => {
  test("& is spoken as and, arrows dropped, pt read as point", () => {
    expect(spoken("Weapons & damage cantrips → 3 columns, text 7.2 pt")).toBe("Weapons and damage cantrips 3 columns, text 7.2 point");
  });

  test("positions are 1-based columns and rows", () => {
    expect(movedText("Skills", { x: 4, y: 11, w: 6, h: 11 })).toBe("Skills moved to column 5, row 12. 6 by 11 cells.");
    expect(addedText("Features & traits", { x: 0, y: 0, w: 6, h: 12 })).toBe("Features and traits added at column 1, row 1. 6 by 12 cells.");
  });

  test("refusals name the other block and the way out", () => {
    expect(cannotText("move", "overlap", "Vitals")).toBe("Cannot move: overlaps Vitals. Alt+arrow swaps them.");
    expect(cannotText("resize", "floor")).toBe("Cannot resize: a block is at least 2 by 2 cells.");
    expect(cannotText("move", "outside")).toBe("Cannot move: that is outside the page.");
    expect(refusedGhostText("overlap", "Vitals")).toBe("Overlaps Vitals (point at it to swap)");
    expect(refusedGhostText("overlap", "Vitals", false)).toBe("Overlaps Vitals");
  });

  test("removal: spoken with the undo key, toast says what stops printing", () => {
    expect(removedText("Features & traits")).toBe("Features and traits removed. Ctrl+Z to undo.");
    expect(removedToast("Features & traits", false, 14)).toBe("Removed Features & traits. 14 entries will no longer print.");
    expect(removedToast("Skills", true)).toBe("Removed Skills. Its content still shows in another block.");
    expect(removedToast("Notes", false)).toBe("Removed Notes. Its content will no longer print.");
  });
});

describe("swap labels (§11.2)", () => {
  const l = makeLayout();
  test("ghosts and the toast use the engine's badges and toast; the spoken form reads naturally", () => {
    const o = swapOutcome(l, "p1-attacks", "p1-skills",
      { name: "Weapons & damage cantrips", arrangementChanged: true, arrangementName: "Name, hit, damage", detail: "→ name, hit, damage, fits" },
      { name: "Skills", arrangementChanged: true, arrangementName: "3 columns", detail: "→ 3 columns, text 7.2 pt" });
    expect(swapGhostA(o)).toBe("⇄ Weapons & damage cantrips: → name, hit, damage, fits");
    expect(swapGhostB(o)).toBe("Skills: → 3 columns, text 7.2 pt");
    expect(swappedToast(o)).toBe("Swapped Weapons & damage cantrips (→ name, hit, damage, fits) and Skills (→ 3 columns, text 7.2 pt).");
    expect(swappedText(o)).toBe("Swapped Weapons and damage cantrips (name, hit, damage, fits) and Skills (3 columns, text 7.2 point).");
  });
});

describe("design announcement", () => {
  const info = (kind: "class" | "expansion" | "general", label: string, name: string): DesignInfo => ({
    choice: "auto", design: { id: "x", name, label, accent: "#123456", kind }, reason: "", fellBack: false, artAmount: 45,
    artFollowsDefault: true, inkUse: { tier: "low", percent: 3, pdfKb: 120 },
  } as DesignInfo);
  test("an expansion says its class", () => {
    expect(designText(info("expansion", "Wizard · Evoker", "Evoker"))).toBe("Design: Wizard, Evoker expansion.");
    expect(designText(info("class", "Wizard", "Wizard"))).toBe("Design: Wizard.");
  });
});
