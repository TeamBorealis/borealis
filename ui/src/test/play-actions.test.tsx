import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";
import type { PlayState } from "../api/contract";
import { MockApi } from "../api/mock";
import { setPhoneForTests, setPhoneOsForTests } from "../lib/phone";
import { poolOf, quickType } from "../pages/play/ActionsPanel";
import { renderApp, seededId } from "./utils";

// GitHub #123 (Jack walljumper): the Play tab's Actions sub-tab groups what a character does on a turn by what it takes.

afterEach(() => { setPhoneForTests(false); setPhoneOsForTests(null); });

async function openActions(name: string, phone = false) {
  if (phone) { setPhoneForTests(true); setPhoneOsForTests("ios"); }
  const api = new MockApi({ aiChunkDelayMs: 1, rng: () => 0.5 });
  const characterId = await seededId(api, name);
  renderApp("/play", { api, openCharacterId: characterId });
  const user = userEvent.setup();
  await user.click(await screen.findByRole("tab", { name: "Actions" }));
  return { api, characterId, user };
}

const list = (name: string) => screen.findByRole("list", { name });

describe("the Actions sub-tab", () => {
  it("lists a feature in every group it has a use in, after the attacks", async () => {
    await openActions("Brannoc");
    expect(within(await list("Attacks")).getAllByRole("listitem").length).toBeGreaterThan(0);
    expect(within(await list("Actions")).getByRole("button", { name: "Mock Feature, description" })).toBeTruthy();
    expect(within(await list("Reactions")).getByRole("button", { name: "Mock Feature, description" })).toBeTruthy();
    expect(within(await list("Bonus Actions")).getByRole("button", { name: "Rage, description" })).toBeTruthy();
  });

  it("spends a use, and stops at none left", async () => {
    const { user, api, characterId } = await openActions("Brannoc");
    const other = await list("Other");
    const use = within(other).getByRole("button", { name: "Use Inspiration Die" });
    await user.click(use);
    await waitFor(() => expect(within(other).getByRole("status").textContent).toBe("2/3"));
    await user.click(use);
    await user.click(use);
    await waitFor(() => expect((use as HTMLButtonElement).disabled).toBe(true));
    const snap = await api.getSnapshot({ characterId });
    expect(snap.play.resources.find((r) => r.id === "inspiration-die")?.current).toBe(0);
  });

  it("switches a state on its row instead of offering a second way to spend", async () => {
    const { user } = await openActions("Brannoc");
    const bonus = await list("Bonus Actions");
    expect(within(bonus).queryByRole("button", { name: "Use Rage" })).toBeNull();
    await user.click(within(bonus).getByRole("switch", { name: "Rage" }));
    await waitFor(() => expect(within(bonus).getByText("Active")).toBeTruthy());
  });

  it("opens a feature's description in a sheet on phones", async () => {
    const { user } = await openActions("Brannoc", true);
    await user.click(within(await list("Actions")).getByRole("button", { name: "Mock Feature, description" }));
    const sheet = await screen.findByRole("dialog", { name: "Mock Feature" });
    expect(within(sheet).getByText(/feature description/)).toBeTruthy();
  });

  it("lists ready spells cast with a Bonus Action or a Reaction", async () => {
    const { api, characterId } = await openActions("Seraphine");
    const snap = await api.getSnapshot({ characterId });
    const quick = snap.spellcasting.classes.flatMap((c) => c.spells).filter((x) => x.ready && quickType(x.casting?.castingTime) !== null);
    expect(quick.length).toBeGreaterThan(0);
    for (const spell of quick) {
      const group = await list(quickType(spell.casting?.castingTime) === "reaction" ? "Reactions" : "Bonus Actions");
      expect(within(group).getByRole("button", { name: `${spell.name}, description` })).toBeTruthy();
    }
  });
});

describe("quickType", () => {
  it.each([
    ["1 bonus action", "bonus_action"], ["Bonus Action", "bonus_action"], ["1 reaction, which you take when you are hit", "reaction"],
    ["Reaction", "reaction"], ["1 action", null], ["Action or Ritual", null], ["10 minutes", null], [undefined, null],
  ])("%s", (time, type) => expect(quickType(time)).toBe(type));
});

describe("poolOf", () => {
  const pool = { id: "focus points", name: "Focus Points", source: "Monk's Focus", max: 5, current: 5, recharge: [], shortRestRegain: 5, longRestRegainAll: true };
  const play = { resources: [pool], resourceCosts: [{ resource: "focus points", option: "Stunning Palm", cost: 2 }] } as unknown as PlayState;
  it("takes the points a feature's cost names", () => expect(poolOf("Stunning Palm", play)).toEqual({ pool, uses: 2 }));
  it("is nothing for a feature without uses", () => expect(poolOf("Martial Arts", play)).toBeNull());
});
