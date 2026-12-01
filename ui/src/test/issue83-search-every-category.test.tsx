import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { MockApi } from "../api/mock";
import type { Api, ItemSummary, Page } from "../api/contract";
import { nameRank, searchEveryCategory } from "../pages/equipment/itemSearch";
import { renderApp, seededId } from "./utils";

// GitHub #83 (suggested by Stephen S.): the equipment filter text searches every category, not only the chosen one.

async function openEquipment() {
  const user = userEvent.setup();
  const api = new MockApi({ aiChunkDelayMs: 1 });
  const id = await seededId(api, "Seraphine");
  renderApp("/equipment", { api, openCharacterId: id });
  const nav = await screen.findByRole("navigation", { name: "Item categories" });
  await within(nav).findByRole("button", { name: /^Armor \(/ });
  const grid = await screen.findByRole("table", { name: "Item catalog" });
  await within(grid).findByRole("button", { name: "Rope" });
  return { user, api, id, nav, grid, filter: screen.getByRole("textbox", { name: "Filter text" }) };
}

const headers = (grid: HTMLElement) => within(grid).getAllByRole("columnheader").map((h) => h.textContent);
const rowOf = async (grid: HTMLElement, name: string) => (await within(grid).findByRole("button", { name })).closest("tr")!;

describe("equipment search over every category (#83)", () => {
  it("filter text finds items of other categories and says where each one is listed", async () => {
    // Arrange: the list shows Adventuring Gear.
    const { user, nav, grid, filter } = await openEquipment();

    // Act
    await user.type(filter, "chain");

    // Assert
    const mail = await rowOf(grid, "Chain Mail");
    expect(within(mail).getByText("Armor")).toBeTruthy();
    expect(headers(grid)).toEqual(["Name", "Category", "Price", "Weight", "Source"]);
    expect(within(grid).queryByRole("button", { name: "Rope" })).toBeNull();
    expect(screen.getByText("All categories")).toBeTruthy();
    expect(within(nav).getAllByRole("button").filter((b) => b.getAttribute("aria-current") === "true")).toEqual([]);
  });

  it("clearing the text brings back the chosen category's own list", async () => {
    // Arrange
    const { user, grid, filter } = await openEquipment();
    await user.type(filter, "chain");
    await rowOf(grid, "Chain Mail");

    // Act
    await user.click(screen.getByRole("button", { name: "Clear" }));

    // Assert
    expect(await within(grid).findByRole("button", { name: "Rope" })).toBeTruthy();
    await waitFor(() => expect(within(grid).queryByRole("button", { name: "Chain Mail" })).toBeNull());
    expect(headers(grid)).not.toContain("Category");
  });

  it("choosing a category while searching shows that category and empties the filter", async () => {
    // Arrange
    const { user, nav, grid, filter } = await openEquipment();
    await user.type(filter, "chain");
    await rowOf(grid, "Chain Mail");

    // Act
    await user.click(within(nav).getByRole("button", { name: /^Weapons \(/ }));

    // Assert
    expect((filter as HTMLInputElement).value).toBe("");
    expect(within(nav).getByRole("button", { name: /^Weapons \(/ }).getAttribute("aria-current")).toBe("true");
    expect(await within(grid).findByRole("button", { name: "Dagger" })).toBeTruthy();
  });

  it("a found item is added to the inventory like any other", async () => {
    // Arrange
    const { user, api, id, grid, filter } = await openEquipment();
    await user.type(filter, "chain mail");

    // Act
    await user.click(await within(grid).findByRole("button", { name: "Chain Mail" }));
    await user.click(screen.getByRole("button", { name: "Add" }));

    // Assert
    await waitFor(async () => expect((await api.getSnapshot({ characterId: id })).inventory.items.map((i) => i.name)).toContain("Chain Mail"));
  });

  it("nothing found in any category says so", async () => {
    const { user, grid, filter } = await openEquipment();
    await user.type(filter, "zzzz");
    expect(await within(grid).findByText("No item in any category matches.")).toBeTruthy();
  });
});

describe("searchEveryCategory", () => {
  const item = (name: string, category: string): ItemSummary =>
    ({ id: `${category}:${name}`, name, type: "item", source: "s", sourceName: "S", shortDescription: "", category, costCp: 0, weight: 0, requiresAttunement: false }) as ItemSummary;

  /** A host whose categories hold these names, in pages of two rows (so paging is exercised). */
  function host(byCategory: Record<string, string[]>): { api: Api; calls: string[] } {
    const calls: string[] = [];
    const api = {
      async searchItems(q: { category?: string; query?: string; offset?: number }): Promise<Page<ItemSummary>> {
        calls.push(`${q.category}@${q.offset ?? 0}`);
        const all = (byCategory[q.category ?? ""] ?? []).filter((n) => n.toLowerCase().includes((q.query ?? "").toLowerCase())).map((n) => item(n, q.category!));
        const from = q.offset ?? 0;
        return { total: all.length, items: all.slice(from, from + 2) };
      },
    } as unknown as Api;
    return { api, calls };
  }

  it("searches each category with every page, labels each row, and ranks the best name matches first", async () => {
    // Arrange
    const { api, calls } = host({ Gear: ["Rope, Hempen", "Climbing Rope Kit", "Ropewalker Boots"], Tools: ["Rope"] });

    // Act
    const page = await searchEveryCategory(api, ["Gear", "Tools"], "rope", "c1");

    // Assert
    expect(page.items.map((i) => [i.name, i.listCategory])).toEqual([
      ["Rope", "Tools"], ["Rope, Hempen", "Gear"], ["Ropewalker Boots", "Gear"], ["Climbing Rope Kit", "Gear"],
    ]);
    expect(page.total).toBe(4);
    expect(calls).toContain("Gear@2");
  });

  it("ranks exact, then prefix, then word prefix, then the rest", () => {
    expect(nameRank("Rope", "rope")).toBe(0);
    expect(nameRank("Ropewalker", "rope")).toBe(1);
    expect(nameRank("Climbing Rope", "rope")).toBe(2);
    expect(nameRank("Tightrope", "rope")).toBe(3);
  });
});
