import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ItemSummary } from "../api/contract";
import { MockApi } from "../api/mock";
import { setPhoneForTests } from "../lib/phone";
import { Popover } from "../pages/builder/Popover";
import { chooseOption, renderApp, seededId } from "./utils";

// GitHub #143 (suggested by Tjop Vaoxad): sorting, filters and a right-click menu on the equipment screen.

afterEach(() => {
  setPhoneForTests(false);
  document.documentElement.classList.remove("phone");
});

async function open(api = new MockApi({ rng: () => 0.5 })) {
  const user = userEvent.setup();
  const id = await seededId(api, "Seraphine");
  renderApp("/equipment", { api, openCharacterId: id });
  const grid = await screen.findByRole("table", { name: "Item catalog" });
  await within(grid).findByRole("button", { name: "Rope" });
  const quantity = async (itemId: string) => (await api.getSnapshot({ characterId: id })).inventory.items.filter((i) => i.itemId === itemId).reduce((n, i) => n + i.quantity, 0);
  const category = async (name: RegExp, item: string) => {
    await user.click(screen.getByRole("button", { name }));
    await within(grid).findByRole("button", { name: item });
  };
  const rowNames = () => [...grid.querySelectorAll("td.eq-name .ap-name")].map((b) => b.textContent);
  const menuOn = async (name: string) => {
    fireEvent.contextMenu(within(grid).getByRole("button", { name }).closest("tr")!);
    return screen.findByRole("menu", { name });
  };
  return { api, id, user, grid, quantity, category, rowNames, menuOn };
}

describe("sorting the catalogue", () => {
  it("a column header sorts the list and says so, by keyboard too", async () => {
    const { user, grid, category, rowNames } = await open();
    await category(/^Armor \(/, "Shield");
    const before = rowNames();
    const header = () => within(grid).getByRole("columnheader", { name: "Price" });
    expect(header().getAttribute("aria-sort")).toBe("none");

    within(header()).getByRole("button", { name: "Price" }).focus();
    await user.keyboard("{Enter}");
    expect(header().getAttribute("aria-sort")).toBe("ascending");
    expect(rowNames().at(-1)).toBe("Plate Armor");

    await user.keyboard("{Enter}");
    expect(header().getAttribute("aria-sort")).toBe("descending");
    expect(rowNames()[0]).toBe("Plate Armor");

    await user.keyboard("{Enter}");
    expect(rowNames()).toEqual(before);
  });

  it("a search keeps its best matches first until a header is chosen there", async () => {
    const { user, grid, rowNames } = await open();
    await user.click(within(grid).getByRole("button", { name: "Price" }));
    await user.type(screen.getByRole("textbox", { name: "Filter text" }), "chain");
    await within(grid).findByRole("button", { name: "Chain Mail" });
    expect(within(grid).getByRole("columnheader", { name: "Price" }).getAttribute("aria-sort")).toBe("none");
    expect(rowNames()).toEqual(["Chain Mail", "Chain Shirt"]);
    await user.click(within(grid).getByRole("button", { name: "Price" }));
    expect(rowNames()).toEqual(["Chain Shirt", "Chain Mail"]);
  });

  it("a phone, which has no column headers, sorts with a list", async () => {
    document.documentElement.classList.add("phone");
    setPhoneForTests(true);
    const api = new MockApi({ rng: () => 0.5 });
    const user = userEvent.setup();
    const id = await seededId(api, "Seraphine");
    renderApp("/equipment", { api, openCharacterId: id });
    await user.click(within(await screen.findByRole("tablist", { name: "Equipment sections" })).getByRole("tab", { name: "Equipment" }));
    const grid = await screen.findByRole("table", { name: "Item catalog" });
    await within(grid).findByRole("button", { name: "Rope" });
    await chooseOption(user, "Sort the list", "Price: high to low");
    expect(grid.querySelector("td.eq-name .ap-name")!.textContent).toBe("Spellbook");
  });
});

describe("filtering the catalogue", () => {
  it("armor types narrow the Armor list and Clear all shows everything again", async () => {
    const { user, category, rowNames } = await open();
    await category(/^Armor \(/, "Shield");
    const all = rowNames();
    await user.click(screen.getByRole("button", { name: "Filters" }));
    const box = await screen.findByRole("dialog", { name: "Filters" });
    await user.click(within(box).getByRole("checkbox", { name: "Shield" }));
    expect(rowNames()).toEqual(["Shield"]);
    expect(screen.getByRole("button", { name: "Filters: 1 on" })).toBeTruthy();
    await user.click(within(box).getByRole("button", { name: "Clear all" }));
    expect(rowNames()).toEqual(all);
  });

  it("magic items filter by rarity and attunement, and show their rarity", async () => {
    const { user, grid, category, rowNames } = await open();
    await category(/^Magic Items \(/, "Cloak Of Protection");
    expect(within(grid).getByRole("columnheader", { name: "Rarity" })).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Filters" }));
    const box = await screen.findByRole("dialog", { name: "Filters" });
    await user.click(within(box).getByRole("checkbox", { name: "No attunement" }));
    expect(rowNames()).toEqual(["Potion Of Healing"]);
    await user.click(within(box).getByRole("checkbox", { name: "Rare" }));
    expect(await within(grid).findByText(/Nothing matches these filters/)).toBeTruthy();
    await user.click(within(grid).getByRole("button", { name: "Clear" }));
    expect(rowNames()).toContain("Cloak Of Protection");
  });

  it("a list with nothing to filter has no Filters button", async () => {
    await open();
    expect(screen.queryByRole("button", { name: "Filters" })).toBeNull();
  });
});

describe("the catalogue's right-click menu", () => {
  it("Add puts one in the inventory and Buy pays for it", async () => {
    const { api, id, user, quantity, menuOn } = await open();
    const had = await quantity("rope");
    const menu = await menuOn("Rope");
    expect(within(menu).getAllByRole("menuitem").map((m) => m.textContent)).toEqual(["Add", "Add Quantity...", "Buy", "Buy Quantity..."]);
    await user.click(within(menu).getByRole("menuitem", { name: "Add" }));
    await waitFor(async () => expect(await quantity("rope")).toBe(had + 1));

    const gp = (await api.getSnapshot({ characterId: id })).inventory.totalGp;
    await user.click(within(await menuOn("Rope")).getByRole("menuitem", { name: "Buy" }));
    await waitFor(async () => expect(await quantity("rope")).toBe(had + 2));
    expect((await api.getSnapshot({ characterId: id })).inventory.totalGp).toBeCloseTo(gp - 1);
  });

  it("opens from the keyboard and Add Quantity asks how many", async () => {
    const { user, grid, quantity } = await open();
    const had = await quantity("torch");
    within(grid).getByRole("button", { name: "Torch" }).focus();
    await user.keyboard("{Shift>}{F10}{/Shift}");
    await user.click(within(await screen.findByRole("menu", { name: "Torch" })).getByRole("menuitem", { name: "Add Quantity..." }));
    const dialog = await screen.findByRole("dialog", { name: "Add Torch" });
    const qty = within(dialog).getByRole("textbox", { name: "Quantity" });
    await user.clear(qty);
    await user.type(qty, "7{Enter}");
    await waitFor(async () => expect(await quantity("torch")).toBe(had + 7));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("Buy Quantity shows the price, and offers to add without paying when the money is short", async () => {
    const { user, category, quantity, menuOn } = await open();
    await category(/^Armor \(/, "Plate Armor");
    await user.click(within(await menuOn("Plate Armor")).getByRole("menuitem", { name: "Buy Quantity..." }));
    const dialog = await screen.findByRole("dialog", { name: "Buy Plate Armor" });
    const qty = within(dialog).getByRole("textbox", { name: "Quantity" });
    await user.clear(qty);
    await user.type(qty, "2");
    expect(within(dialog).getByText("3000 gp")).toBeTruthy();
    await user.click(within(dialog).getByRole("button", { name: "Buy" }));
    await user.click(await screen.findByRole("button", { name: "Add anyway" }));
    await waitFor(async () => expect(await quantity("plate-armor")).toBe(2));
  });

  it("a generic magic item asks for its base first", async () => {
    const api = new MockApi({ rng: () => 0.5 });
    const bases = (await api.searchItems({ category: "Weapons" })).items.filter((i: ItemSummary) => ["dagger", "mace"].includes(i.id));
    api.listBaseItems = async ({ itemId }) => (itemId === "ring-of-protection" ? bases : []);
    const calls: unknown[] = [];
    const add = api.addItem.bind(api);
    api.addItem = (a) => { calls.push(a); return add(a); };
    const { id, user, category, menuOn } = await open(api);
    await category(/^Magic Items \(/, "Ring Of Protection");
    await user.click(within(await menuOn("Ring Of Protection")).getByRole("menuitem", { name: "Add" }));
    const dialog = await screen.findByRole("dialog", { name: "Add Ring Of Protection" });
    expect(calls).toEqual([]);
    expect(within(dialog).getByRole("button", { name: "Add" }).hasAttribute("disabled")).toBe(true);
    await user.selectOptions(await within(dialog).findByRole("combobox", { name: "Base item" }), "Mace");
    await user.click(within(dialog).getByRole("button", { name: "Add" }));
    await waitFor(() => expect(calls).toEqual([{ characterId: id, itemId: "ring-of-protection", quantity: 1, buy: false, baseItemId: "mace" }]));
  });
});

describe("sorting the inventory", () => {
  it("Sort reorders the lines for good", async () => {
    const { api, id, user } = await open();
    const inv = await screen.findByRole("region", { name: "Inventory" });
    await user.click(within(inv).getByRole("button", { name: "Sort" }));
    const menu = await screen.findByRole("menu", { name: "Sort the inventory" });
    expect(within(menu).getAllByRole("menuitem").map((m) => m.textContent)).toEqual(["Name", "Equipped First", "Type"]);
    await user.click(within(menu).getByRole("menuitem", { name: "Name" }));
    await waitFor(async () => {
      const names = (await api.getSnapshot({ characterId: id })).inventory.items.map((i) => i.displayName);
      expect(names.length).toBeGreaterThan(2);
      expect(names).toEqual([...names].sort((a, b) => a.localeCompare(b)));
    });
  });
});

describe("the filter popup", () => {
  /** Where a 200 px popup lands for a 30 px anchor at `top` in the 768 px test window. */
  const topFor = (top: number) => {
    const anchor = document.createElement("button");
    anchor.getBoundingClientRect = () => new DOMRect(20, top, 100, 30);
    const height = vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(200);
    const view = render(<Popover anchor={anchor} align="start" onClose={() => {}}><p>Options</p></Popover>);
    const at = (screen.getByText("Options").parentElement as HTMLElement).style.top;
    view.unmount();
    height.mockRestore();
    return at;
  };
  it("opens under its button, and over it at the end of the window", () => {
    expect(window.innerHeight).toBe(768);
    expect(topFor(100)).toBe("132px");
    expect(topFor(700)).toBe("498px");
  });
});
