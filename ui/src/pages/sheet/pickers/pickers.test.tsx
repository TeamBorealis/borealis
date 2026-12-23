import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import type { DesignInfo, DesignSummary, InkUse, LayoutList } from "../../../api/types/sheetLayout";
import { listMockDesigns } from "../../../api/mock/sheet-designs";
import { ArtSlider, artValueText } from "./ArtSlider";
import { ClassicSwitch } from "./ClassicSwitch";
import { DesignPicker, designButtonLabel, designRows } from "./DesignPicker";
import { inkUseLine } from "./inkUse";
import { LayoutPicker, layoutSections } from "./LayoutPicker";

const LOW: InkUse = { tier: "low", percent: 2.4, pdfKb: 71.2 };
const DESIGNS: DesignSummary[] = listMockDesigns();
const INFO: DesignInfo = {
  choice: "auto", design: { id: "expansion.wizard.evoker", name: "Evoker", label: "Wizard · Evoker", accent: "#B4532A", kind: "expansion" },
  reason: "Wizard · Evoker expansion: Wizard 7 is the highest class (Fighter 2), and its subclass Evoker has an expansion",
  fellBack: false, artAmount: 45, artFollowsDefault: true, inkUse: LOW,
};

function Slider({ start = 45, onCommit = () => undefined }: { start?: number; onCommit?: (v: number) => void }) {
  const [v, setV] = useState(start);
  return <ArtSlider value={v} onChange={setV} onCommit={onCommit} inkUse={LOW} />;
}

describe("ink-use line (§9.9, U22)", () => {
  it("names the tier and the share of the page; the editor adds the PDF size", () => {
    expect(inkUseLine(LOW)).toBe("Ink use: low (about 2% of the page)");
    expect(inkUseLine(LOW, true)).toBe("Ink use: low (about 2% of the page), adds about 71 kB to the PDF");
  });
});

describe("ArtSlider (§9.9, §15)", () => {
  it("steps by 1 with arrows, 10 with Page Up/Down, and jumps with Home/End, committing each step", () => {
    const commit = vi.fn();
    render(<Slider onCommit={commit} />);
    const s = screen.getByRole("slider", { name: "Art amount" });
    fireEvent.keyDown(s, { key: "ArrowRight" });
    expect((s as HTMLInputElement).value).toBe("46");
    fireEvent.keyDown(s, { key: "ArrowLeft" });
    fireEvent.keyDown(s, { key: "ArrowDown" });
    expect((s as HTMLInputElement).value).toBe("44");
    fireEvent.keyDown(s, { key: "PageUp" });
    expect((s as HTMLInputElement).value).toBe("54");
    fireEvent.keyDown(s, { key: "PageDown" });
    fireEvent.keyDown(s, { key: "PageDown" });
    expect((s as HTMLInputElement).value).toBe("34");
    fireEvent.keyDown(s, { key: "End" });
    expect((s as HTMLInputElement).value).toBe("100");
    fireEvent.keyDown(s, { key: "PageUp" });
    expect((s as HTMLInputElement).value).toBe("100");
    fireEvent.keyDown(s, { key: "Home" });
    expect((s as HTMLInputElement).value).toBe("0");
    expect(commit.mock.calls.map((c) => c[0])).toEqual([46, 45, 44, 54, 44, 34, 100, 0]);
  });

  it("announces the value with its tick and the ink-use line, and shows the three ticks", () => {
    render(<Slider />);
    const s = screen.getByRole("slider", { name: "Art amount" });
    expect(s.getAttribute("aria-valuetext")).toBe("45, Today's look. Ink use: low (about 2% of the page)");
    expect(artValueText(60, LOW)).toBe("60. Ink use: low (about 2% of the page)");
    expect(screen.getByText("Plain")).toBeTruthy();
    expect(screen.getByText("Rich")).toBeTruthy();
    expect(screen.getByText("Ink use: low (about 2% of the page)")).toBeTruthy();
  });
});

describe("DesignPicker (§9.2)", () => {
  it("lists Auto with its reason, the general design, then each class followed by its expansions", () => {
    const rows = designRows(DESIGNS, "auto", INFO);
    expect(rows[0]).toMatchObject({ value: "auto", sub: `Now: Wizard · Evoker. ${INFO.reason}` });
    expect(rows[1]).toMatchObject({ value: "borealis", title: "Borealis", section: "General" });
    const wiz = rows.findIndex((r) => r.value === "class.wizard");
    expect(rows[wiz + 1]).toMatchObject({ value: "expansion.wizard.evoker", nested: true });
    expect(rows.filter((r) => r.nested)).toHaveLength(12);
    // 12 SRD classes and the Gunslinger, which has no expansions.
    expect(rows.filter((r) => !r.nested && r.value.startsWith("class."))).toHaveLength(13);
    const gun = rows.findIndex((r) => r.value === "class.gunslinger");
    expect(rows[gun + 1]).toMatchObject({ value: "class.monk", nested: false });
    expect(designRows(DESIGNS, "borealis", null)[0]!.sub).toBe("Follows the character's highest class");
  });

  it("labels the button with the choice", () => {
    expect(designButtonLabel(DESIGNS, "auto", INFO)).toBe("Auto · Wizard · Evoker");
    expect(designButtonLabel(DESIGNS, "borealis", null)).toBe("Borealis");
    expect(designButtonLabel(DESIGNS, "expansion.fighter.champion", null)).toBe("Fighter · Champion");
  });

  it("opens a menu of radio items, picks with the keyboard and closes on Escape", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<DesignPicker designs={DESIGNS} value="auto" info={INFO} onChange={onChange} />);
    await user.click(screen.getByRole("button", { name: /Design/ }));
    const menu = screen.getByRole("menu", { name: "Design" });
    const checked = within(menu).getByRole("menuitemradio", { checked: true });
    expect(checked.textContent).toContain("Auto (highest class)");
    expect(document.activeElement).toBe(checked);
    await user.keyboard("{ArrowDown}");
    expect(document.activeElement).toBe(within(menu).getByRole("menuitemradio", { name: /^Borealis/ }));
    await user.keyboard("{Enter}");
    expect(onChange).toHaveBeenCalledWith("borealis");
    expect(screen.queryByRole("menu")).toBeNull();
    await user.click(screen.getByRole("button", { name: /Design/ }));
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).toBeNull();
    expect(document.activeElement).toBe(screen.getByRole("button", { name: /Design/ }));
  });
});

describe("LayoutPicker and ClassicSwitch (§10, §10.1)", () => {
  const list: LayoutList = {
    layouts: [
      { id: "builtin:borealis", name: "Borealis", description: "", author: "", builtin: true, style: "borealis", edition: "any", thumbnail: [{ blocks: [{ kind: "header", x: 0, y: 0, w: 12, h: 5 }] }], editedMs: null },
      { id: "builtin:classic", name: "Classic", description: "", author: "", builtin: true, style: "classic", edition: "any", thumbnail: [{ blocks: [] }], editedMs: null },
      { id: "u1", name: "Mine", description: "Dense", author: "", builtin: false, style: "borealis", edition: "any", thumbnail: [{ blocks: [] }], editedMs: 5 },
    ],
    defaultId: "u1", effectiveId: "u1", classic: false, note: null, leavesOut: [],
  };

  it("groups built-ins and My layouts, marks the one in use, and picks by keyboard", async () => {
    expect(layoutSections(list).map((s) => [s.title, s.layouts.length])).toEqual([["Built-in", 2], ["My layouts", 1]]);
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<LayoutPicker list={list} value="u1" onChange={onChange} dirty />);
    expect(screen.getByRole("button", { name: /Mine \(unsaved changes\)/ })).toBeTruthy();
    await user.click(screen.getByRole("button", { name: /Layout/ }));
    const box = screen.getByRole("listbox", { name: "Layout" });
    expect(within(box).getByRole("option", { selected: true }).textContent).toContain("MineIn use");
    await user.keyboard("{Home}{Enter}");
    expect(onChange).toHaveBeenCalledWith("builtin:borealis");
  });

  it("the Classic switch reports its state", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<ClassicSwitch on={false} onChange={onChange} />);
    await user.click(screen.getByRole("switch", { name: "Classic" }));
    expect(onChange).toHaveBeenCalledWith(true);
  });
});
