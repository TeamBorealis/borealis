import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { CompanionState } from "../api/contract";
import { MockApi } from "../api/mock";
import { CompanionQuickView } from "../components/shell/CompanionQuickView";
import { renderApp, seededId } from "./utils";

const base: CompanionState = {
  id: "granted", granted: true, notes: "", customTraits: [], armorClassBonus: 0, hitPointsBonus: 0, speedBonus: 0,
  creature: { id: "ID_WOLF", name: "Wolf", type: "companion", source: "Test" }, name: "Pip", portrait: null,
  armorClass: 12, hp: 9, armorClassNote: null, hpNote: null, challenge: "1/8", speed: 40,
  abilities: { str: 14, dex: 12, con: 10, int: 2, wis: 10, cha: 6 },
  proficiency: 2, initiative: 1, build: "Medium beast, unaligned", flySpeed: 0, climbSpeed: 30, swimSpeed: 0, burrowSpeed: 0,
  skills: [{ name: "Perception", ability: "WIS", bonus: 2 }], passivePerception: 12,
  saves: [{ name: "Strength", ability: "STR", bonus: 2 }], senses: "", languages: "—", defenses: [],
  traits: [{ name: "Keen Hearing", text: "Advantage on hearing checks." }], actions: [{ name: "Bite", text: "Melee attack." }], reactions: [],
};

async function open(companion: CompanionState) {
  const api = new MockApi();
  const id = await seededId(api, "Seraphine");
  const load = api.loadCharacter.bind(api);
  vi.spyOn(api, "loadCharacter").mockImplementation(async (a) => ({ ...(await load(a)), companion, companions: [companion] }));
  const user = userEvent.setup();
  renderApp("/manage", { api, openCharacterId: id });
  return user;
}

describe("the Manage > Companion tab", () => {
  it("holds the identity, combat overview, name and gallery without a redundant CR tile", async () => {
    const user = await open(base);
    await user.click(await screen.findByRole("tab", { name: "Companion" }));
    const section = await screen.findByRole("region", { name: "COMPANION" });
    expect(within(section).getByText("A companion that accompanies you on your adventures and is trained to fight alongside you.")).toBeTruthy();
    expect(within(section).getByLabelText("Companion Name")).toHaveProperty("value", "Pip");
    expect(within(section).getByRole("button", { name: "Companions Gallery" }).classList.contains("mg-tool")).toBe(true);
    expect(within(section).queryByText("CR")).toBeNull();
    expect(within(section).queryByText("AC")).toBeNull();
    expect(within(section).getByText("Armor Class")).toBeTruthy();
    expect(within(section).getByText("9 / 9")).toBeTruthy();
  });

  // U18 (approved addition, like U8): Aurora hides the tab without a companion; Borealis always shows it so any character can add one (#13).
  it("shows the Companion tab without a companion, with an empty state and Add Companion", async () => {
    const api = new MockApi();
    const id = await seededId(api, "Seraphine");
    const user = userEvent.setup();
    renderApp("/manage", { api, openCharacterId: id });
    await user.click(await screen.findByRole("tab", { name: "Companion" }));
    const section = await screen.findByRole("region", { name: "COMPANION" });
    expect(within(section).getByText(/No companion yet/)).toBeTruthy();
    expect(within(section).queryByLabelText("Companion Name")).toBeNull();
    await user.click(within(section).getByRole("button", { name: "Add Companion" }));
    const dialog = await screen.findByRole("dialog", { name: "Add Companion" });
    await user.type(within(dialog).getByRole("searchbox", { name: "Search creatures" }), "wolf");
    await user.click(await within(dialog).findByRole("button", { name: /^Wolf/ }));
    expect(await within(section).findByLabelText("Companion Name")).toHaveProperty("value", "Wolf");
    const snap = await api.getSnapshot({ characterId: id });
    expect(snap.companions.map((c) => c.creature?.name ?? null)).toEqual(["Wolf"]);
  });
});

describe("the information slider, companion context", () => {
  async function slider(companion: CompanionState) {
    const user = await open(companion);
    await user.click(await screen.findByRole("button", { name: "Seraphine Vale" }));
    await user.click(await screen.findByRole("button", { name: "SWITCH TO COMPANION" }));
    return { user, panel: within(await screen.findByLabelText("Companion")) };
  }

  it("prints name, build, the headline strip in Aurora's order and the scores with modifiers", async () => {
    const { panel } = await slider(base);
    expect(screen.getByText("WOLF")).toBeTruthy();
    expect(panel.getByText("Medium beast, unaligned")).toBeTruthy();
    const strip = panel.getByText("Proficiency:").parentElement;
    expect(strip?.textContent).toBe("Proficiency: +2Initiative: +1AC: 12Speed: 40ftHP: 9");
    expect(panel.getByText("14 (+2)")).toBeTruthy();
    expect(panel.getByText("6 (-2)")).toBeTruthy();
    expect(panel.queryByText(/CR|challenge/i)).toBeNull();
  });

  it("shows AC and HP text in the slot when the stat block gives a formula (IM12a)", async () => {
    const { panel } = await slider({ ...base, armorClass: 0, hp: 0, armorClassNote: "11 + the level of the spell", hpNote: "40 + 10 for each spell level above 4th" });
    const strip = panel.getByText("Proficiency:").parentElement;
    expect(strip?.textContent).toContain("AC: 11 + the level of the spell");
    expect(strip?.textContent).toContain("HP: 40 + 10 for each spell level above 4th");
  });

  it("opens every section by default (orchestrator default; Aurora's is unknown)", async () => {
    const { panel } = await slider(base);
    expect(panel.getByText("Passive Perception")).toBeTruthy();
    expect(panel.getByText("Keen Hearing.")).toBeTruthy();
    expect(panel.getByText("Bite.")).toBeTruthy();
    expect(panel.getAllByText("n/a").length).toBeGreaterThan(0);
  });

  it("lists the sections and the speed rows that exist, and switches back to the character", async () => {
    const { user, panel } = await slider(base);
    for (const t of ["Skills", "Traits", "Actions", "Reactions", "Additional Statistics & Breakdown"]) expect(panel.getByText(t)).toBeTruthy();
    expect(panel.getByText("Climb Speed")).toBeTruthy();
    expect(panel.queryByText("Fly Speed")).toBeNull();
    expect((screen.getByRole("button", { name: "SWITCH TO COMPANION" }) as HTMLButtonElement).disabled).toBe(true);
    await user.click(screen.getByRole("button", { name: "SWITCH TO CHARACTER" }));
    expect(screen.queryByLabelText("Companion")).toBeNull();
  });

  it("shows the saving throws, damage and condition lines, senses and languages as the sheet prints them (U21)", async () => {
    const saves = [["Strength", "STR", 2], ["Dexterity", "DEX", 1], ["Constitution", "CON", 0], ["Intelligence", "INT", -4], ["Wisdom", "WIS", 0], ["Charisma", "CHA", -2]] as const;
    const { panel } = await slider({
      ...base, saves: saves.map(([name, ability, bonus]) => ({ name, ability, bonus })), senses: "Darkvision 60 ft.",
      defenses: [{ name: "Damage Resistances", text: "Poison" }, { name: "Condition Immunities", text: "Poisoned" }],
    });
    const list = panel.getByRole("list", { name: "Saving Throws" });
    expect([...list.querySelectorAll("li")].map((li) => li.textContent)).toEqual(["+2Strength", "+1Dexterity", "+0Constitution", "-4Intelligence", "+0Wisdom", "-2Charisma"]);
    const titles = [...document.querySelectorAll(".qv-companion .aur-expander-title")].map((e) => e.textContent);
    expect(titles.indexOf("Saving Throws")).toBe(titles.indexOf("Skills") - 1);
    const lines = [...document.querySelectorAll(".qv-companion .qv-statline")].map((p) => p.textContent);
    expect(lines).toEqual(["Damage Resistances Poison", "Condition Immunities Poisoned", "Senses Darkvision 60 ft.", "Languages \u2014"]);
  });

  it("prints no Senses line for a creature without senses, and the mock companions carry their own lines", async () => {
    const { panel } = await slider(base);
    expect(panel.queryByText("Senses")).toBeNull();
    expect(panel.getByText("Languages")).toBeTruthy();
    const api = new MockApi();
    const id = await seededId(api, "Seraphine");
    const added = await api.addCompanion({ characterId: id, creatureId: "ID_SRD51_MONSTER_OWL" });
    const owl = added.companions.find((c) => c.creature?.name === "Owl")!;
    render(<CompanionQuickView companion={owl} />);
    const view = within(screen.getAllByLabelText("Companion").at(-1)!);
    const owlSaves = [...view.getByRole("list", { name: "Saving Throws" }).querySelectorAll("li")].map((li) => li.textContent);
    expect(owlSaves).toEqual(["-4Strength", "+1Dexterity", "-1Constitution", "-4Intelligence", "+1Wisdom", "-2Charisma"]);
    expect(view.getByText("Senses").parentElement?.textContent).toBe("Senses Darkvision 120 ft.");
  });
});
