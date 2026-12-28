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
