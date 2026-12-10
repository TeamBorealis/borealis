import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { MockApi } from "../api/mock/MockApi";
import { parseRules, readCss } from "./cssRules";
import { renderApp } from "./utils";

// GitHub #99 (reported by Jack walljumper): in the homebrew class's LEVELS grid, a level with more features than fit on one
// line wrapped them onto a second line that ran over the next level's row (a level 1 feature showed under level 2). The
// FEATURES cell was itself the flex box, and the grid's cell height (`.ap-grid td { height: 21px }`) is a fixed height on a
// flex box (only a table cell treats it as a minimum), so the row never grew. The chips now sit in a flex box inside a
// plain table cell, which grows with them.

const rules = parseRules(readCss("pages/homebrew/class/class.css"));
const decls = (sel: string) => rules.filter((r) => r.selectors.includes(sel)).flatMap((r) => r.body.split(";").map((d) => d.trim().replace(/\s+/g, " ")));

describe("homebrew class LEVELS grid rows (#99)", () => {
  it("wraps a level's features inside its row: the cell is a table cell holding the flex box", async () => {
    const user = userEvent.setup();
    const api = new MockApi({ creatorEnabled: true });
    const pack = await api.homebrewCreatePack({ request: { name: "Ember Isles", code: "EMB", edition: "dnd2024" } });
    renderApp(`/homebrew/${pack.id}`, { api });
    await user.click(await screen.findByRole("button", { name: "New element" }));
    const flyout = await screen.findByRole("dialog", { name: "New element" });
    await user.click(within(flyout).getByRole("radio", { name: /^Class A class/ }));
    await user.type(within(flyout).getByLabelText("Name"), "Beast Tamer");
    await user.click(within(flyout).getByRole("button", { name: "Create" }));
    await waitFor(() => expect((screen.getByRole("textbox", { name: /^Name/ }) as HTMLInputElement).value).toBe("Beast Tamer"));
    await user.click(within(screen.getByRole("region", { name: "Element editor" })).getByRole("tab", { name: "LEVELS" }));
    const grid = await screen.findByRole("table", { name: "Features by level" });

    for (const row of grid.querySelectorAll<HTMLElement>("tbody tr")) {
      const cell = row.querySelectorAll("td")[1]!;
      expect(cell.classList.contains("hb-level-features"), `level ${row.dataset.level}`).toBe(false);
      const box = cell.firstElementChild as HTMLElement;
      expect(box.tagName).toBe("DIV");
      expect(box.classList.contains("hb-level-features")).toBe(true);
      expect(within(box).getByRole("button", { name: `Add a feature at level ${row.dataset.level}` })).toBeTruthy();
    }
    const level4 = grid.querySelector<HTMLElement>('tr[data-level="4"] .hb-level-features')!;
    expect(within(level4).getByRole("button", { name: "Ability Score Improvement" })).toBeTruthy();
  });

  it("the flex box wraps its chips and sets no fixed height", () => {
    const box = decls(".hb-level-features");
    expect(box).toEqual(expect.arrayContaining(["display: flex", "flex-wrap: wrap"]));
    expect(box.some((d) => d.startsWith("height:"))).toBe(false);
    expect(rules.some((r) => r.selectors.some((s) => /td\.hb-level-features/.test(s)))).toBe(false);
  });
});
