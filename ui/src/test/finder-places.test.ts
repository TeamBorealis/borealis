import { describe, expect, it } from "vitest";
import type { HomebrewForm } from "../api/contract";
import { MOCK_BLOCK_CATALOG, MOCK_STAT_CATALOG } from "../api/mock/homebrew-catalog";
import { MOCK_KIND_DESCRIPTORS } from "../api/mock/homebrew-kinds";
import { addChild, newClassForm } from "../api/mock/homebrew-class";
import { HOW_TO } from "../pages/homebrew/find/howto";
import phrases from "../pages/homebrew/find/phrases.json";
import { buildPlaces, isRulePlace, memberOf, type Place, ruleStart } from "../pages/homebrew/find/places";
import { canReach, choicesIn, kindsFor, pathOf, spotsIn } from "../pages/homebrew/find/where";

// The creator's search (find/): its list of places follows the creator's own catalogs (the mock's are generated from
// `borealis-authoring`), so a field, rule or statistic added there fails here until `phrases.json` says how players ask
// for it.

const KINDS = MOCK_KIND_DESCRIPTORS;
const PLACES = buildPlaces(KINDS, MOCK_BLOCK_CATALOG, MOCK_STAT_CATALOG);
const place = (id: string): Place => PLACES.find((p) => p.id === id)!;
const kind = (id: string) => KINDS.find((k) => k.id === id)!;
const FEWEST_PHRASES = 5;

describe("the places the creator's search knows", () => {
  it("each has its own id", () => {
    expect(new Set(PLACES.map((p) => p.id)).size).toBe(PLACES.length);
  });

  it("each has the words players use for it: a new field, rule or statistic needs a line in find/phrases.json", () => {
    const words = phrases as Record<string, string[]>;
    expect(PLACES.filter((p) => (words[p.id] ?? []).length < FEWEST_PHRASES).map((p) => p.id)).toEqual([]);
  });

  it("no phrases are left for a place that is gone", () => {
    const known = new Set(PLACES.map((p) => p.id));
    expect(Object.keys(phrases).filter((id) => !known.has(id))).toEqual([]);
  });

  it("no phrase is empty or listed twice for a place", () => {
    for (const [id, list] of Object.entries(phrases as Record<string, string[]>)) {
      expect(list.every((p) => p.trim() === p && p !== ""), id).toBe(true);
      expect(new Set(list).size, id).toBe(list.length);
    }
  });

  it("every place can be reached in some element, except the parts no window shows", () => {
    // a trait's saving throw fields and a background's characteristics part have no control of their own in the creator
    expect(PLACES.filter((p) => !canReach(p, KINDS)).map((p) => p.id)).toEqual(["kind:backgroundCharacteristics", "field:save", "field:saveDc", "field:castingAbility"]);
    for (const p of PLACES) for (const k of KINDS.filter((x) => x.group !== "child")) {
      for (const s of spotsIn(k, p, KINDS)) expect(k.tabs.some((t) => t.id === s.tab), `${p.id} in ${k.id}`).toBe(true);
    }
  });

  it("a statistic that needs a class or level is left to pick, never filled in as a pattern", () => {
    for (const p of PLACES.filter((x) => x.group === "stat")) for (const word of ["wizard", "level 3", ""]) {
      expect(JSON.stringify(ruleStart(p, word, null).preset), p.id).not.toMatch(/\{\w+\}/);
    }
  });

  it("every place has a path to show, with no ids in it", () => {
    for (const p of PLACES) {
      expect(p.title, p.id).not.toBe("");
      expect([...pathOf(p, KINDS, null), p.title].join(" > "), p.id).not.toMatch(/ID_|undefined|\{/);
    }
  });
});

describe("how-to answers", () => {
  it.each(HOW_TO.map((h) => [h.id, h] as const))("%s opens a rule that exists, with fields it has and a statistic the creator knows", (_id, how) => {
    const rule = MOCK_BLOCK_CATALOG.find((b) => b.kind === how.rule);
    expect(rule).toBeDefined();
    for (const edition of ["dnd2014", "dnd2024", null] as const) {
      const preset = how.preset?.(edition) ?? {};
      for (const key of Object.keys(preset)) expect(rule!.fields.map((f) => f.key)).toContain(key);
      if (typeof preset.name === "string") expect(MOCK_STAT_CATALOG.flatMap((g) => g.stats).map((s) => s.name)).toContain(preset.name);
    }
    if (how.statFamily) expect(place(`stat:${how.statFamily}`)).toBeDefined();
  });

  it("the statistic follows the skill typed; with none it is left to pick", () => {
    expect(ruleStart(place("how:swapSkillAbility"), "nature with wisdom", null).preset).toEqual({ name: "nature:misc" });
    expect(ruleStart(place("how:swapSkillAbility"), "another ability for a skill", null).preset).toEqual({});
    expect(memberOf(place("stat:{ability}:save:misc"), "con save bonus")?.name).toBe("constitution:save:misc");
    expect(ruleStart(place("stat:{skill}:misc"), "a skill", null).hint).toMatch(/Under Statistic/);
  });

  it("a second attack is written as the element's edition writes it", () => {
    expect(ruleStart(place("how:extraAttack"), "", "dnd2014").preset).toMatchObject({ name: "attacks:extra", value: "1" });
    expect(ruleStart(place("how:extraAttack"), "", "dnd2024").preset).toMatchObject({ name: "extra attack:count", value: "2" });
  });

  it("fills in the choices the words name", () => {
    const preset = (id: string, query: string) => ruleStart(place(id), query, null).preset;
    expect(preset("rule:skill_bonus", "bonus to stealth")).toEqual({ skills: ["Stealth"] });
    expect(preset("rule:skill_bonus", "add to sleight of hand and stealth")).toEqual({ skills: ["Sleight of Hand", "Stealth"] });
    expect(preset("rule:skill_bonus", "bonus to a skill")).toEqual({});
    expect(preset("rule:condition_immunity", "immune to frightened")).toEqual({ conditions: ["frightened"] });
    expect(preset("rule:sense", "darkvision")).toEqual({ sense: "darkvision" });
    expect(preset("rule:sense", "darkvision or blindsight")).toEqual({});
  });

  it("a rule that only works in a state opens the state", () => {
    const start = ruleStart(place("rule:speed_multiply"), "double speed", null);
    expect(start.kind).toBe("toggle");
    expect(start.hint).toContain("While on");
  });
});

describe("where a place is in the open element", () => {
  const form = (): HomebrewForm => addChild(newClassForm(KINDS, "dnd2024"), { key: "n9", kind: "classFeature", fields: { name: "Vow" }, blocks: [], children: [], preserved: [] }, KINDS)!;

  it("a class: its own features, a new one, then the class; the features it makes for itself are left out", () => {
    const choices = choicesIn(form(), kind("class"), place("rule:grant"), KINDS, "dnd2024");
    expect(choices.map((c) => c.id)).toEqual(["part:n9", "new:classFeature", "own:rules"]);
    expect(choices[0]).toMatchObject({ label: "Vow", detail: "Class feature, level 1" });
  });

  it("an element with one place for it needs no question", () => {
    const item: HomebrewForm = { key: "i", kind: "item", fields: { name: "Lamp" }, blocks: [], children: [], preserved: [] };
    expect(choicesIn(item, kind("item"), place("rule:grant"), KINDS, null)).toHaveLength(1);
    expect(choicesIn(item, kind("item"), place("field:weight"), KINDS, null)).toHaveLength(1);
    expect(choicesIn(item, kind("item"), place("field:hitDie"), KINDS, null)).toEqual([]);
  });

  it("a class's spellcasting is on its SPELLCASTING tab", () => {
    const casts = PLACES.find((p) => p.key === "casterType")!;
    expect(spotsIn(kind("class"), casts, KINDS)).toEqual([{ tab: "spellcasting", field: "casterType", caster: true }]);
  });

  it("a field of the other edition is not offered", () => {
    const boon = PLACES.find((p) => p.key === "epicBoon")!;
    expect(spotsIn(kind("class"), boon, KINDS, "dnd2024")).toHaveLength(1);
  });

  it("new elements for a rule are the main kinds; for a field, the kinds that have it", () => {
    expect(kindsFor(place("rule:grant"), KINDS).every((k) => k.group === "main")).toBe(true);
    expect(kindsFor(place("field:hitDie"), KINDS).map((k) => k.id)).toEqual(["class"]);
    expect(PLACES.filter((p) => isRulePlace(p) && kindsFor(p, KINDS).length === 0)).toEqual([]);
  });

  it("the path starts at the open element", () => {
    expect(pathOf(place("rule:grant"), KINDS, kind("subclass"))).toEqual(["Subclass", "Levels", "Subclass feature", "Rules", "Add rule", "Basic"]);
    expect(pathOf(place("rule:grant"), KINDS, null)).toEqual(["Any element", "Rules", "Add rule", "Basic"]);
    expect(pathOf(place("field:hitDie"), KINDS, null)).toEqual(["Class", "General"]);
  });
});
