import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { MockApi } from "../api/mock/MockApi";
import { LINKS } from "../lib/links";
import { renderApp } from "./utils";
import "../pages/homebrew/PackWorkspace";
import "../pages/homebrew/HomebrewHome";

// "Find in the creator": what a player types leads to the place itself. The dialog, "Where?", the way through sub-tabs
// and feature windows to a field or a new rule, the home page's way in, and Add rule's search.

type User = ReturnType<typeof userEvent.setup>;

const FIND = "{Control>}k{/Control}";
const findDialog = () => screen.findByRole("dialog", { name: "Find in the creator" });
const whereDialog = () => screen.findByRole("dialog", { name: "Where?" });
const editor = () => screen.findByRole("region", { name: "Element editor" });

async function start(kind: string | null, name = "Ashen Oath", edition: "dnd2014" | "dnd2024" = "dnd2024") {
  const user = userEvent.setup();
  const api = new MockApi({ creatorEnabled: true });
  const pack = await api.homebrewCreatePack({ request: { name: "Ember Isles", code: "EMB", edition } });
  let query = "";
  if (kind) {
    const fresh = await api.homebrewNewDraft({ packId: pack.id, kind });
    const view = await api.homebrewUpdateDraft({ draftId: fresh.draftId, form: { ...fresh.form, fields: { ...fresh.form.fields, name } } });
    query = `?draft=${view.draftId}`;
  }
  renderApp(`/homebrew/${pack.id}${query}`, { api });
  if (kind) await editor(); else await screen.findByRole("button", { name: "Find in the creator" });
  return { user, api, pack };
}

/** Types a search and chooses the result with this name (or this place id). */
async function choose(user: User, words: string, result: RegExp | string) {
  await user.keyboard(FIND);
  const dialog = await findDialog();
  await user.type(within(dialog).getByRole("combobox"), words);
  const hit = () => (typeof result === "string" ? dialog.querySelector<HTMLElement>(`[data-place="${result}"]`)! : within(dialog).getByRole("option", { name: result }));
  await waitFor(() => expect(hit()).toBeTruthy());
  await user.click(hit());
}

describe("find in an open element", () => {
  it("another ability for a skill, in a subclass: the way there is shown, a new feature is made, the rule opens filled in", async () => {
    const { user } = await start("subclass");
    await user.keyboard(FIND);
    const dialog = await findDialog();
    await user.type(within(dialog).getByRole("combobox"), "use wisdom instead of intelligence for nature");
    const hit = await within(dialog).findByRole("option", { name: /^Use a different ability for a skill/ });
    expect(hit.textContent).toContain(": Subclass, Levels, Subclass feature, Rules, Add rule");
    await user.click(hit);

    await user.click(within(await whereDialog()).getByRole("option", { name: /^New subclass feature/ }));

    const rule = await screen.findByRole("dialog", { name: "New rule: Changes a number" });
    expect(within(rule).getByText("Nature bonus")).toBeTruthy();
    expect(within(rule).getByRole("note").textContent).toMatch(/Add this rule twice/);
    expect(screen.getByRole("dialog", { name: /^Subclass feature:/ })).toBeTruthy();
    // it opens once: closing it leaves the feature's window
    await user.click(within(rule).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /^New rule/ })).toBeNull());
    expect(screen.getByRole("dialog", { name: /^Subclass feature:/ })).toBeTruthy();
  });

  it("a rule in an element with one place for it goes straight there, by keyboard alone", async () => {
    const { user } = await start("item", "Lamp");
    await user.keyboard(FIND);
    await user.type(within(await findDialog()).getByRole("combobox"), "crit on 19");
    await screen.findByRole("option", { name: /^Critical/ });
    await user.keyboard("{ArrowDown}{ArrowUp}{Enter}");
    expect(await screen.findByRole("dialog", { name: /^New rule: Critical/ })).toBeTruthy();
    expect(screen.queryByRole("dialog", { name: "Where?" })).toBeNull();
  });

  it("a field opens its sub-tab and takes the focus", async () => {
    const { user } = await start("class");
    await choose(user, "multiclass prerequisite", "field:mcPrerequisite");
    await waitFor(() => expect(screen.getByRole("tab", { name: "MULTICLASS" }).getAttribute("aria-selected")).toBe("true"));
    await waitFor(() => expect(document.querySelector(".hb-found-mark")?.contains(document.activeElement)).toBe(true));
  });

  it("spellcasting of a class that has none leads to Add spellcasting", async () => {
    const { user } = await start("class");
    await choose(user, "caster type", /^Caster type/);
    await waitFor(() => expect(document.activeElement?.textContent).toBe("Add spellcasting"));
  });

  it("Back returns to the results with the words kept; Escape closes", async () => {
    const { user } = await start("subclass");
    await choose(user, "resistance to fire", /^Give a damage resistance/);
    await user.click(within(await whereDialog()).getByRole("button", { name: "Back" }));
    expect((within(await findDialog()).getByRole("combobox") as HTMLInputElement).value).toBe("resistance to fire");
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });
});

describe("find with nothing open", () => {
  it("offers a new element of a fitting kind, makes it and goes on", async () => {
    const { user } = await start(null);
    await choose(user, "hit die", /^Hit die/);
    await user.click(within(await whereDialog()).getByRole("option", { name: /^New class ?:/ }));
    await editor();
    await waitFor(() => expect(document.querySelector('#hb-f-hitDie')?.contains(document.activeElement)).toBe(true));
  });

  it("a kind opens New element with it chosen", async () => {
    const { user } = await start(null);
    await choose(user, "make a new monster", "kind:creature");
    const flyout = await screen.findByRole("dialog", { name: "New element" });
    expect(within(flyout).getByRole("radio", { name: /^Creature/ }).getAttribute("aria-checked")).toBe("true");
  });

  it("nothing found says so, and help is a press away", async () => {
    const { user, api } = await start(null);
    const open = vi.spyOn(api, "openLink");
    await user.keyboard(FIND);
    const dialog = await findDialog();
    await user.type(within(dialog).getByRole("combobox"), "qzxv wkjq");
    expect((await within(dialog).findByRole("status")).textContent).toMatch(/Nothing matches/);
    await user.click(within(dialog).getByRole("button", { name: "Ask on Discord" }));
    expect(open).toHaveBeenCalledWith({ url: LINKS.support });
  });

  it("Spell Lists opens from the search", async () => {
    const { user } = await start(null);
    await choose(user, "spell lists", /^Spell Lists/);
    await waitFor(() => expect(document.querySelector(".hb-lists-view")).toBeTruthy());
  });
});

describe("find that opens another element first", () => {
  it("makes a feature in the new class, with nothing open before", async () => {
    const { user, api } = await start(null);
    const made = vi.spyOn(api, "homebrewNewDraft");
    await choose(user, "sneak attack class feature", "kind:classFeature");
    await user.click(within(await whereDialog()).getByRole("option", { name: /^New class ?:/ }));
    expect(await screen.findByRole("dialog", { name: /^Class feature:/ })).toBeTruthy();
    expect(made.mock.calls.map(([a]) => a.kind)).toEqual(["class", "classFeature"]);
  });

  it("makes it in the new class, and leaves the class that was open alone", async () => {
    const { user, api } = await start("class", "Alpha");
    const alpha = (await api.homebrewListDrafts())[0]!.draftId;
    const made = vi.spyOn(api, "homebrewNewDraft");
    const written = vi.spyOn(api, "homebrewUpdateDraft");
    // Alpha has a feature, so a feature's own field asks where
    await choose(user, "class feature", "kind:classFeature");
    await user.click(within(await screen.findByRole("dialog", { name: /^Class feature:/ })).getByRole("button", { name: "Done" }));
    await choose(user, "the crunch of the feature", "field:rules#rules");
    await user.click(within(await whereDialog()).getByRole("button", { name: "In another element..." }));
    await user.click(within(await whereDialog()).getByRole("option", { name: /^New class ?:/ }));
    await waitFor(() => expect(screen.getByRole("dialog", { name: /^Class feature:/ }).querySelector(".hb-found-mark")).toBeTruthy());

    const parents = made.mock.calls.map(([a]) => a).filter((a) => a.kind === "classFeature").map((a) => a.parentId);
    expect(parents).toHaveLength(2);
    expect(parents[0]).toBe(alpha);
    expect(parents[1]).not.toBe(alpha);
    await waitFor(() => expect(written.mock.calls.some(([a]) => a.draftId === parents[1])).toBe(true));
    for (const [a] of written.mock.calls) expect(a.form.fields.name === "Alpha").toBe(a.draftId === alpha);
  });
});

describe("find in a 2014 pack", () => {
  it("offers nothing that has no such field, and says why", async () => {
    const { user, api } = await start(null, "", "dnd2014");
    const made = vi.spyOn(api, "homebrewNewDraft");
    await choose(user, "origin feat", "field:originFeat");
    const where = await whereDialog();
    expect(within(where).getByRole("status").textContent).toMatch(/belongs to the other edition/);
    expect(within(where).queryByRole("option")).toBeNull();
    expect(made).not.toHaveBeenCalled();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("still finds the 2014 fields", async () => {
    const { user } = await start(null, "", "dnd2014");
    await choose(user, "personality traits", "field:personalityTraits");
    await user.click(within(await whereDialog()).getByRole("option", { name: /^New background/ }));
    await editor();
    await waitFor(() => expect(document.querySelector(".hb-found-mark")).toBeTruthy());
  });
});

describe("find on SPELL LISTS", () => {
  it("leaves the lists for the new element", async () => {
    const { user } = await start(null);
    await choose(user, "spell lists", /^Spell Lists/);
    await waitFor(() => expect(document.querySelector(".hb-lists-view")).toBeTruthy());
    await choose(user, "make a new monster", "kind:creature");
    expect(await screen.findByRole("dialog", { name: "New element" })).toBeTruthy();
    expect(document.querySelector(".hb-lists-view")).toBeNull();
  });
});

describe("the home page's search", () => {
  it("opens the pack at the place", async () => {
    const user = userEvent.setup();
    const api = new MockApi({ creatorEnabled: true });
    await api.homebrewCreatePack({ request: { name: "Ember Isles", code: "EMB", edition: "dnd2024" } });
    renderApp("/homebrew", { api });
    await screen.findByRole("grid", { name: "Homebrew packs" });
    await choose(user, "hit die", /^Hit die/);
    expect(await whereDialog()).toBeTruthy();
    expect(screen.getByText("Ember Isles", { selector: ".hb-ws-pack" })).toBeTruthy();
  });

  it("with no pack, makes one first and then goes on", async () => {
    const user = userEvent.setup();
    const api = new MockApi({ creatorEnabled: true });
    for (const p of (await api.listPacks()).filter((x) => x.kind === "homebrew")) await api.removePack({ packId: p.id });
    renderApp("/homebrew", { api });
    await screen.findByRole("grid", { name: "Homebrew packs" });
    await choose(user, "hit die", /^Hit die/);
    expect(await screen.findByRole("dialog", { name: "New pack" })).toBeTruthy();
  });
});

describe("Add rule's search", () => {
  it("finds a rule by what it does and fills in the statistic", async () => {
    const { user } = await start("item", "Lamp");
    await user.click(within(await editor()).getByRole("tab", { name: "RULES" }));
    await user.click(await screen.findByRole("button", { name: "Add rule" }));
    const menu = await screen.findByRole("dialog", { name: "Add a rule" });
    await user.type(within(menu).getByRole("searchbox", { name: "Search rules" }), "bonus to stealth");
    await user.click(await within(menu).findByRole("button", { name: /^Stealth bonus/ }));
    expect(within(await screen.findByRole("dialog", { name: "New rule: Changes a number" })).getByText("Stealth bonus")).toBeTruthy();
  });
});
