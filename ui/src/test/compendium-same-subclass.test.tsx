import { screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { ElementSummary } from "../api/contract";
import { MockApi } from "../api/mock/MockApi";
import { rowOfElement, rowsNeedingClass } from "../pages/compendium/searchModel";
import { renderApp } from "./utils";

// GitHub #140: an imported book can hold a subclass twice, for the 2014 and for the 2024 class.

const subclass = (id: string, name: string, subclassOf?: string): ElementSummary => ({
  id, name, type: "archetype", source: "Book", sourceName: "Book", shortDescription: "", prerequisites: null,
  rulesets: ["dnd2014"], ...(subclassOf ? { subclassOf } : {}),
});
const TWICE = [subclass("A14", "Star Mind", "2014 Sorcerer"), subclass("A24", "Star Mind", "2024 Sorcerer"), subclass("B", "Iron Hand", "2014 Monk")];

describe("compendium: the same subclass for two classes", () => {
  it("only rows that read the same need their class", () => {
    expect([...rowsNeedingClass(TWICE.map(rowOfElement))]).toEqual(["A14", "A24"]);
  });

  it("two copies for one class, or without a known class, are left as they are", () => {
    const rows = [subclass("A", "Star Mind", "2014 Sorcerer"), subclass("B", "Star Mind", "2014 Sorcerer"), subclass("C", "Iron Hand"), subclass("D", "Iron Hand")];
    expect(rowsNeedingClass(rows.map(rowOfElement)).size).toBe(0);
  });

  it("the rows show the class", async () => {
    const api = new MockApi({ latencyMs: 0 });
    api.searchCompendium = async () => ({ total: TWICE.length, items: TWICE });
    renderApp("/compendium", { api });
    const list = await screen.findByRole("list", { name: /^Compendium results/ });
    const names = within(list).getAllByRole("button").map((b) => b.querySelector(".n")?.textContent);
    expect(names).toEqual(["Star Mind (2014 Sorcerer)", "Star Mind (2024 Sorcerer)", "Iron Hand"]);
  });
});
