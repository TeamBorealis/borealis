import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { MockApi } from "../api/mock/MockApi";
import { renderApp } from "./utils";
import "../pages/homebrew/PackWorkspace";

// Undo and redo inside a feature dialog (a trait of a species): the creator's keys wait while a dialog is open, so the
// dialog answers Ctrl+Z itself. It takes back what was done in it, never a change of the element behind it.

type User = ReturnType<typeof userEvent.setup>;

const UNDO = "{Control>}z{/Control}";
const REDO = "{Control>}{Shift>}z{/Shift}{/Control}";
const nameIn = (dialog: HTMLElement) => within(dialog).getByRole("textbox", { name: /^Name/ }) as HTMLInputElement;
const traitDialog = () => screen.findByRole("dialog", { name: /^Racial trait:/ });
const editor = () => screen.getByRole("region", { name: "Element editor" });

/** A new species with a trait just made in it, its dialog open. */
async function openNewTrait(user: User): Promise<HTMLElement> {
  const api = new MockApi({ creatorEnabled: true });
  const pack = await api.homebrewCreatePack({ request: { name: "Ember Isles", code: "EMB", edition: "dnd2024" } });
  renderApp(`/homebrew/${pack.id}`, { api });
  await user.click(await screen.findByRole("button", { name: "New element" }));
  const flyout = await screen.findByRole("dialog", { name: "New element" });
  await user.click(within(flyout).getByRole("radio", { name: /^Species A 2024 species/ }));
  await user.type(within(flyout).getByLabelText("Name"), "Emberkin");
  await user.click(within(flyout).getByRole("button", { name: "Create" }));
  await waitFor(() => expect(nameIn(editor()).value).toBe("Emberkin"));
  await user.click(within(within(editor()).getByRole("group", { name: "Traits" })).getByRole("button", { name: "Add a racial trait" }));
  return traitDialog();
}

describe("a trait's own fields", () => {
  it("shows the breath weapon's save and DC and the ability its spells use, and an option's damage type", async () => {
    const user = userEvent.setup();
    const dialog = await openNewTrait(user);
    for (const title of ["Breath weapon", "Spells"]) expect(within(dialog).getByRole("heading", { name: title })).toBeTruthy();
    await user.selectOptions(within(dialog).getByRole("combobox", { name: /^Saving throw/ }), "dexterity");
    await user.type(within(dialog).getByRole("textbox", { name: /^Save DC/ }), "8+constitution+proficiency");
    expect(within(dialog).getByRole("combobox", { name: /^Spellcasting ability/ })).toBeTruthy();
    expect((within(dialog).getByRole("combobox", { name: /^Saving throw/ }) as HTMLSelectElement).value).toBe("dexterity");

    await user.click(within(within(dialog).getByRole("group", { name: "Lineage options" })).getByRole("button", { name: "Add a species trait option" }));
    const option = await screen.findByRole("dialog", { name: /^Species trait option:/ });
    expect(within(option).getByRole("combobox", { name: /^Damage type/ })).toBeTruthy();
  });
});

describe("undo in a feature dialog", () => {
  it("Ctrl+Z takes back the typing in the dialog and Ctrl+Shift+Z brings it back", async () => {
    const user = userEvent.setup();
    const dialog = await openNewTrait(user);
    const before = nameIn(dialog).value;
    await user.type(nameIn(dialog), "Glow");

    await user.keyboard(UNDO);
    expect(nameIn(dialog).value).toBe(before);

    await user.keyboard(REDO);
    expect(nameIn(dialog).value).toBe(`${before}Glow`);
  });

  it("the buttons do the same without a keyboard, and are off when there is nothing to take back or bring back", async () => {
    const user = userEvent.setup();
    const dialog = await openNewTrait(user);
    const button = (name: string) => within(dialog).getByRole("button", { name }) as HTMLButtonElement;
    const before = nameIn(dialog).value;
    expect([button("Undo").disabled, button("Redo").disabled]).toEqual([true, true]);
    await user.type(nameIn(dialog), "Glow");

    await user.click(button("Undo"));
    expect(nameIn(dialog).value).toBe(before);
    expect([button("Undo").disabled, button("Redo").disabled]).toEqual([true, false]);

    await user.click(button("Redo"));
    expect(nameIn(dialog).value).toBe(`${before}Glow`);
    expect([button("Undo").disabled, button("Redo").disabled]).toEqual([false, true]);
  });

  it("stops at what the dialog opened with: the trait stays and so does the element behind it", async () => {
    const user = userEvent.setup();
    const dialog = await openNewTrait(user);
    await user.type(nameIn(dialog), "Glow");

    await user.keyboard(UNDO + UNDO + UNDO);

    expect(await traitDialog()).toBeTruthy();
    await user.click(within(dialog).getByRole("button", { name: "Done" }));
    expect(nameIn(editor()).value).toBe("Emberkin");
    expect(within(within(editor()).getByRole("group", { name: "Traits" })).getAllByRole("listitem")).toHaveLength(1);
  });

  it("redo brings back only what was undone in the dialog, not a step undone before it opened", async () => {
    const user = userEvent.setup();
    const dialog = await openNewTrait(user);
    await user.type(nameIn(dialog), "Glow");
    await user.click(within(dialog).getByRole("button", { name: "Done" }));
    await user.click(within(editor()).getByRole("button", { name: "Undo" }));
    await user.click(within(within(editor()).getByRole("group", { name: "Traits" })).getAllByRole("listitem")[0]!.querySelector<HTMLElement>(".hb-feature-name")!);
    const again = await traitDialog();
    const before = nameIn(again).value;

    await user.keyboard(REDO);

    expect(nameIn(again).value).toBe(before);
    await user.click(within(again).getByRole("button", { name: "Done" }));
    expect((within(editor()).getByRole("button", { name: "Redo" }) as HTMLButtonElement).disabled).toBe(false);
  });

  it("a rule dialog on top keeps the keys to itself: the feature behind it is not changed", async () => {
    const user = userEvent.setup();
    const dialog = await openNewTrait(user);
    await user.type(nameIn(dialog), "Glow");
    const typed = nameIn(dialog).value;
    await user.click(within(dialog).getByRole("button", { name: "Add rule" }));
    await screen.findByRole("dialog", { name: "Add a rule" });

    await user.keyboard(UNDO);

    expect(nameIn(dialog).value).toBe(typed);
  });

  it("with an option's dialog open over the trait's, one press undoes one step, in the option", async () => {
    const user = userEvent.setup();
    const dialog = await openNewTrait(user);
    await user.type(nameIn(dialog), "Lineage");
    const trait = nameIn(dialog).value;
    await user.click(within(within(dialog).getByRole("group", { name: "Lineage options" })).getByRole("button", { name: "Add a species trait option" }));
    const option = await screen.findByRole("dialog", { name: /^Species trait option:/ });
    const before = nameIn(option).value;
    await user.type(nameIn(option), "Ash");

    await user.keyboard(UNDO + UNDO);

    expect(nameIn(option).value).toBe(before);
    expect(nameIn(dialog).value).toBe(trait);
  });
});
