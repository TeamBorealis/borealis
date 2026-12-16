import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { ClassSpellcasting, PlayState, SpellEntry } from "../api/contract";
import { CasterCard } from "../pages/play/SpellsPanel";

const spendResource = vi.fn(async () => ({}));
vi.mock("../pages/play/playQueue", () => ({
  usePlayMutate: () => async (fn: (api: unknown, characterId: string) => Promise<unknown>) => {
    await fn({ spendResource }, "c1");
    return true;
  },
}));
vi.mock("../components", async (orig) => ({ ...(await orig<object>()), useToast: () => ({ push: () => undefined }) }));

/**
 * Spells Aurora-format content grants with no spellcasting name (an invocation's spell, a race's innate spells) form one
 * "Other Spells" block, as on Aurora's sheet. Play lists them with where they came from, and without a Cast button: they
 * are cast at will, as rituals or with the feature's own uses, never with a class's spell slot.
 */
const spell = (id: string, name: string, level: number, grantedFrom: string): SpellEntry => ({
  id, name, level, school: "Evocation", prepared: false, alwaysPrepared: false, origin: "class", slotId: null, canReplace: false,
  concentration: false, ritual: false, casting: null, sourceName: "", ready: true, grantedFrom,
});

const block: ClassSpellcasting = {
  classSlotId: "caster-other-spells", className: "Other Spells", ability: "" as ClassSpellcasting["ability"], saveDc: 0, attackBonus: 0,
  attackRoll: 0, model: "known", cantripsMax: 0, cantripsKnown: 1, preparedMax: 0, preparedCount: 0, maxSpellLevel: 0,
  pact: null, other: true,
  spells: [spell("ID_T_LIGHTS", "Dancing Lights", 0, "Gloom Elf"), spell("ID_T_FIRE", "Faerie Fire", 1, "Gloom Elf")],
};

const play = {
  spellSlots: [{ level: 1, max: 2, used: 0 }], pactSlots: null, concentration: null, concentrationSpells: [],
} as unknown as PlayState;

describe("Play: Other Spells", () => {
  it("lists the spells with their source, no attack or DC row and no Cast button", () => {
    render(<CasterCard c={block} play={play} selectedId={null} onSelect={() => undefined} />);
    expect(screen.getByText("Other Spells")).toBeTruthy();
    expect(screen.queryByText("Other Spells spells")).toBeNull();
    expect(screen.getByRole("button", { name: "Faerie Fire, description" })).toBeTruthy();
    expect(screen.getAllByText("(Gloom Elf)")).toHaveLength(2);
    expect(screen.queryByText(/Save DC/)).toBeNull();
    expect(screen.queryByRole("button", { name: /^Cast Faerie Fire/ })).toBeNull();
  });

  it("lists a feat's spells picked with no casting ability (U19), named after the option that picked them", () => {
    const feat: ClassSpellcasting = {
      ...block, spells: [spell("ID_T_STRIKE", "True Strike", 0, "Wizard"), spell("ID_T_FAMILIAR", "Find Familiar", 1, "Wizard")],
    };
    render(<CasterCard c={feat} play={play} selectedId={null} onSelect={() => undefined} />);
    expect(screen.getByRole("button", { name: "True Strike, description" })).toBeTruthy();
    expect(screen.getAllByText("(Wizard)")).toHaveLength(2);
    expect(screen.queryByText("Spell attack")).toBeNull();
    expect(screen.queryByRole("button", { name: /^Cast Find Familiar/ })).toBeNull();
  });

  it("casts a spell its feature gives a free cast, spending that use (#117)", () => {
    const withFreeCast = {
      ...play,
      freeCasts: [{ spell: "ID_T_FIRE", name: "Faerie Fire", uses: 1, usesRule: "1", recharge: "long_rest", alsoWithSlots: true, source: "ID_T_TRAIT" }],
      resources: [{ id: "free_cast:ID_T_TRAIT:ID_T_FIRE", name: "Faerie Fire (free cast)", max: 1, current: 1, source: "Gloom Elf", recharge: ["long_rest"], shortRestRegain: null, longRestRegainAll: true }],
    } as unknown as PlayState;
    render(<CasterCard c={block} play={withFreeCast} selectedId={null} onSelect={() => undefined} />);
    const cast = screen.getByRole("button", { name: "Cast Faerie Fire, free cast" });
    fireEvent.click(cast);
    expect(spendResource).toHaveBeenCalledWith({ characterId: "c1", resourceId: "free_cast:ID_T_TRAIT:ID_T_FIRE", uses: 1 });
    // the cantrip is cast at will: no button
    expect(screen.queryByRole("button", { name: /^Cast Dancing Lights/ })).toBeNull();
  });
});
