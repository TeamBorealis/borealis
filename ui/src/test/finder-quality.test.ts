import { describe, expect, it } from "vitest";
import { MOCK_BLOCK_CATALOG, MOCK_STAT_CATALOG } from "../api/mock/homebrew-catalog";
import { MOCK_KIND_DESCRIPTORS } from "../api/mock/homebrew-kinds";
import phrases from "../pages/homebrew/find/phrases.json";
import { buildPlaces } from "../pages/homebrew/find/places";
import { canReach } from "../pages/homebrew/find/where";
import { makeFinder } from "../pages/homebrew/find/useFinder";
import { slips, stem, tokensOf } from "../pages/homebrew/find/words";
import searches from "./fixtures/creator-searches.json";

// How well the creator's search answers. The searches in the fixture were written apart from the phrases: `tuned` ones
// set the weights, `unseen` ones never did. The floors sit just under what the search reaches, so a change that makes it
// worse fails here.

const finder = makeFinder(buildPlaces(MOCK_KIND_DESCRIPTORS, MOCK_BLOCK_CATALOG, MOCK_STAT_CATALOG).filter((p) => canReach(p, MOCK_KIND_DESCRIPTORS)), phrases);
const ids = (q: string, open?: string[]) => finder.find(q, open && new Set(open)).map((p) => p.id);
const share = (list: readonly { q: string; ok: string[] }[], top: number) =>
  list.filter((s) => ids(s.q).slice(0, top).some((id) => s.ok.includes(id))).length / list.length;

describe("the creator's search", () => {
  it("answers players' searches in the first results", () => {
    expect(share(searches.tuned, 5)).toBeGreaterThanOrEqual(0.95);
    expect(share(searches.unseen, 1)).toBeGreaterThanOrEqual(0.73);
    expect(share(searches.unseen, 5)).toBeGreaterThanOrEqual(0.92);
  });

  it.each([
    "nature with wisdom", "use wisdom instead of intelligence for nature", "non standard ability score for a skill",
    "druid rolls nature checks with wisdom", "ability score affecting skill bonus",
  ])("%s: another ability for a skill", (q) => {
    expect(ids(q).slice(0, 3)).toContain("how:swapSkillAbility");
  });

  it.each([["resistance to fire", "how:damageResistance"], ["immune to poison damage", "how:damageResistance"], ["learn elvish", "how:giveLanguage"], ["attack twice", "how:extraAttack"],
    ["spell list", "action:spellLists"], ["hit die", "field:hitDie"], ["crit on 19", "rule:critical_range"], ["wildshape", "rule:beast_forms"]])("%s: %s", (q, id) => {
    expect(ids(q).slice(0, 3)).toContain(id);
  });

  it("answers while a word is still being typed, and forgives a slip", () => {
    expect(ids("critic").slice(0, 3)).toContain("rule:critical_range");
    expect(ids("attunment").slice(0, 3)).toContain("field:attunement");
    expect(ids("resistence to fire").slice(0, 3)).toContain("how:damageResistance");
  });

  it("puts a place of the open element before the same words elsewhere", () => {
    const at = (list: string[], id: string) => list.indexOf(id);
    const speed = ids("speed", ["species", "racialTrait"]);
    expect(at(speed, "field:speed")).toBeGreaterThanOrEqual(0);
    expect(at(speed, "field:speed")).toBeLessThanOrEqual(at(ids("speed"), "field:speed"));
  });

  it("says nothing for words it does not know", () => {
    expect(ids("qzxv wkjq")).toEqual([]);
    expect(ids("   ")).toEqual([]);
    expect(ids("!?")).toEqual([]);
  });
});

describe("words", () => {
  it("cuts endings, drops filler, counts slips", () => {
    expect(["crits", "raging", "abilities", "saves"].map(stem)).toEqual(["crit", "rag", "ability", "sav"]);
    expect(tokensOf("I want to add a bonus to the save")).toEqual(["bonus", "sav"]);
    expect(slips("lengedary", "legendary", 2)).toBe(2);
    expect(slips("form", "from", 1)).toBe(1);
    expect(slips("cat", "castle", 2)).toBeNull();
  });
});
