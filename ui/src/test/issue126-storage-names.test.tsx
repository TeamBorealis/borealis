import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";
import { MockApi } from "../api/mock";
import { setPhoneForTests } from "../lib/phone";
import { renderApp, seededId } from "./utils";

// GitHub #126: the two storage containers can be renamed from an item's details, beside the Store buttons. The
// backend command existed, but no screen called it, so every character kept the names it started with.

const LAYOUTS = [["desktop", false], ["phone", true]] as const;

afterEach(() => {
  setPhoneForTests(false);
  document.documentElement.classList.remove("phone");
});

/** Open the details of a rope in Brannoc's inventory (the mock names his containers Backpack and Storage 2). */
async function openRopeDetails(phone = false) {
  if (phone) {
    document.documentElement.classList.add("phone");
    setPhoneForTests(true);
  }
  const user = userEvent.setup();
  const api = new MockApi({ rng: () => 0.5 });
  const id = await seededId(api, "Brannoc");
  await api.addItem({ characterId: id, itemId: "rope", quantity: 1, buy: false });
  renderApp("/equipment", { api, openCharacterId: id });
  if (phone) await user.click(await screen.findByRole("tab", { name: "Inventory" }));
  const inventory = await screen.findByRole("region", { name: "Inventory" });
  await user.click(await within(inventory).findByRole("button", { name: /^Select Rope/ }));
  await user.click(within(screen.getByRole("toolbar", { name: "Inventory actions" })).getByRole("button", { name: "Details" }));
  await screen.findByRole("dialog");
  return { user, api, id, inventory };
}

async function renameTo(user: ReturnType<typeof userEvent.setup>, first: string, second: string) {
  await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Rename storage…" }));
  const form = await screen.findByRole("dialog", { name: "Storage names" });
  for (const [label, value] of [["Storage 1", first], ["Storage 2", second]] as const) {
    const field = within(form).getByLabelText(label);
    await user.clear(field);
    await user.type(field, value);
  }
  await user.click(within(form).getByRole("button", { name: "Save" }));
  return form;
}

describe.each(LAYOUTS)("renaming the storage containers (%s)", (_layout, phone) => {
  it("the form starts with the current names, and saving renames the Store buttons and what is stored", async () => {
    const { user, api, id, inventory } = await openRopeDetails(phone);
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Rename storage…" }));
    const form = await screen.findByRole("dialog", { name: "Storage names" });
    expect(within(form).getByLabelText("Storage 1")).toHaveProperty("value", "Backpack");
    expect(within(form).getByLabelText("Storage 2")).toHaveProperty("value", "Storage 2");
    await user.click(within(form).getByRole("button", { name: "Cancel" }));

    await renameTo(user, "Pack", "Mule");

    const details = await screen.findByRole("dialog", { name: "Rope" });
    await user.click(within(details).getByRole("button", { name: "Store in Mule" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect((await api.getSnapshot({ characterId: id })).inventory.storageNames).toEqual(["Pack", "Mule"]);
    expect(await within(inventory).findByText("Stored: Mule")).toBeTruthy();
  });
});

describe("refused or cancelled storage names", () => {
  it("two names that differ only in case are refused in the form, and nothing changes", async () => {
    const { user, api, id } = await openRopeDetails();

    const form = await renameTo(user, "Pack", "pack");

    expect(await within(form).findByRole("alert")).toHaveProperty("textContent", "The two storages need different names.");
    expect(screen.getByRole("dialog", { name: "Storage names" })).toBe(form);
    expect((await api.getSnapshot({ characterId: id })).inventory.storageNames).toEqual(["Backpack", "Storage 2"]);
  });

  it("Cancel goes back to the item's details without renaming", async () => {
    const { user, api, id } = await openRopeDetails();
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Rename storage…" }));
    const form = await screen.findByRole("dialog", { name: "Storage names" });
    await user.clear(within(form).getByLabelText("Storage 1"));
    await user.type(within(form).getByLabelText("Storage 1"), "Pack");

    await user.click(within(form).getByRole("button", { name: "Cancel" }));

    expect(await within(await screen.findByRole("dialog", { name: "Rope" })).findByRole("button", { name: "Store in Backpack" })).toBeTruthy();
    expect((await api.getSnapshot({ characterId: id })).inventory.storageNames).toEqual(["Backpack", "Storage 2"]);
  });
});
