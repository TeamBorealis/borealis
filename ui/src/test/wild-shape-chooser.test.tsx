import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { PlayWildShape } from "../api/contract";
import { WildShapeChooser } from "../pages/equipment/LoadoutTab";

/**
 * GitHub #98 (Jack walljumper, Discord): the 2014 druid's Wild Shape takes any Beast it has seen (no number of known
 * forms), may bar swimming forms, and gives no temporary hit points. The 2024 limits read as before.
 */
vi.mock("../state/CharacterContext", () => ({ useCharacter: () => ({ mutate: vi.fn() }) }));

const form = (id: string, name: string, cr: string, speed: string) => ({ id, name, cr, ac: 12, hp: 10, speed });
const WOLF = form("wolf", "Wolf", "1/4", "40 ft.");
const BOAR = form("boar", "Boar", "1/4", "40 ft.");

const shape = (over: Partial<PlayWildShape>): PlayWildShape => ({
  source: "Wild Shape", druidLevel: 2, changeOn: "", maxForms: 2, unlimitedForms: false, maxCr: "1/4", flyAllowed: false,
  swimAllowed: true, durationHours: 1, tempHp: 2, known: [WOLF], options: [WOLF, BOAR], invalid: [], ...over,
});

describe("the Wild Shape chooser", () => {
  it("a 2014 druid: any number of known beasts, no swimming, no temporary hit points", () => {
    render(<WildShapeChooser ws={shape({ maxForms: 2, unlimitedForms: true, swimAllowed: false, tempHp: 0, known: [WOLF] })} />);
    expect(screen.getByText("1 known")).toBeTruthy();
    expect(screen.getByText("Up to CR 1/4, no flying, no swimming · 1 h · any Beast you have seen")).toBeTruthy();
    expect((screen.getByRole("button", { name: "Learn Boar" }) as HTMLButtonElement).disabled).toBe(false);
  });

  it("a 2024 druid: the number of forms, temporary hit points, and Learn closed when full", () => {
    render(<WildShapeChooser ws={shape({ maxForms: 1 })} />);
    expect(screen.getByText("1 of 1 forms")).toBeTruthy();
    expect(screen.getByText("Up to CR 1/4, no flying · 1 h · 2 temp HP")).toBeTruthy();
    expect((screen.getByRole("button", { name: "Learn Boar" }) as HTMLButtonElement).disabled).toBe(true);
  });
});
