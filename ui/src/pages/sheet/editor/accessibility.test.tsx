import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import { MockApi } from "../../../api/mock";
import type { DesignSummary } from "../../../api/types/sheetLayout";
import { renderApp, seededId } from "../../../test/utils";
import { DesignPicker } from "../pickers";
import { EditorToasts } from "./EditorToasts";

// #87 M8 accessibility pass (spec §15) for the layout editor, the pickers and the phone screen: names, focus, live
// announcements, contrast, reduced motion and the menu / radio patterns. The keyboard map itself is in keyboard.test.ts and
// LayoutEditor.test.tsx; the end-to-end keyboard-only script and axe run in e2e/tests/sheet-layouts.

const EDITOR_LOAD_MS = 20_000;

/** A stylesheet's text (vitest gives `?raw` CSS imports as empty strings). */
const css = (rel: string): string => readFileSync(new URL(rel, import.meta.url), "utf8");
const editorCss = css("./editor.css");
const pickersCss = css("../pickers/pickers.css");
const tokensCss = css("../../../styles/tokens.css");

/* ---------- colours ---------- */

function luminance(hex: string): number {
  const h = hex.replace("#", "");
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
}

export function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
}

/** The editor's custom properties (`--le-*`) from its stylesheet. */
const VARS = Object.fromEntries([...editorCss.matchAll(/(--le-[\w-]+):\s*(#[0-9a-fA-F]{6})/g)].map((m) => [m[1]!, m[2]!]));

/** The declarations of one exact selector in the editor's stylesheet. */
function rule(selector: string): string {
  const at = editorCss.split("\n").find((l) => l.startsWith(`${selector} {`));
  if (!at) throw new Error(`no rule ${selector}`);
  return at;
}

/** A colour property of a rule, with `var(--le-x)` resolved. */
function colour(selector: string, prop: "color" | "background"): string {
  const m = new RegExp(`(?:^|[;{\\s])${prop}:\\s*(var\\((--le-[\\w-]+)\\)|#[0-9a-fA-F]{6})`).exec(rule(selector));
  if (!m) throw new Error(`${selector} has no ${prop}`);
  return m[2] ? VARS[m[2]]! : m[1]!;
}

describe("#87 editor contrast (§15: text at least 4.5:1)", () => {
  const panel = VARS["--le-panel"]!;
  const bar = VARS["--le-panel-2"]!;
  const page = "#ffffff";
  const cases: [string, string, string][] = [
    ["body text on the panels", VARS["--le-text"]!, panel],
    ["muted text on the panels", VARS["--le-muted"]!, panel],
    ["muted text on the toolbar and status bar", VARS["--le-muted"]!, bar],
    ["warnings on the status bar", VARS["--le-warn"]!, bar],
    ["palette sizes", colour(".le-pi .mn", "color"), panel],
    ["help text", colour(".le-help", "color"), panel],
    ["keyboard hints", colour(".le-kbd", "color"), panel],
    ["overflow badges", "#ffffff", colour(".le-badge", "background")],
    ["shrunk-text badges", "#ffffff", colour(".le-badge.small", "background")],
    ["printed-whole badges", "#ffffff", colour(".le-badge.bad", "background")],
    ["block kinds drawn on the page", colour(".le-blk-kind", "color"), page],
    ["the continuation page note", colour(".le-cont-note", "color"), page],
    ["the selected block's tag", colour(".le-tag", "color"), colour(".le-tag", "background")],
  ];
  it.each(cases)("%s", (_, fg, bg) => {
    expect(contrast(fg, bg)).toBeGreaterThanOrEqual(4.5);
  });

  it("keeps the dim grey for disabled controls only", () => {
    const uses = editorCss.split("\n").filter((l) => l.includes("var(--le-dim)")).map((l) => l.slice(0, l.indexOf("{")).trim());
    expect(uses.every((sel) => sel.includes(":disabled"))).toBe(true);
  });
});

describe("#87 reduced motion and focus (§15)", () => {
  it("has no animations, and the app turns every transition off for reduced motion", () => {
    expect(editorCss).not.toMatch(/animation\s*:/);
    expect(pickersCss).not.toMatch(/animation\s*:/);
    const reduced = /@media \(prefers-reduced-motion: reduce\) \{[^}]*transition-duration: 0\.01ms !important;/.exec(tokensCss);
    expect(reduced).not.toBeNull();
  });

  it("draws a 2 px gold focus ring on blocks at every zoom", () => {
    expect(rule(".le-blk:focus-visible")).toContain("outline: calc(2px / var(--le-scale, 1)) solid var(--le-gold)");
    expect(editorCss).not.toMatch(/^\.le-blk:focus \{ outline: none; \}/m);
  });
});

describe("#87 editor frame", () => {
  it("gives the toolbar, error banner, page and status bar a row each, so the status bar keeps its row without an error", () => {
    expect(editorCss).toContain("grid-template-rows: auto auto 1fr 26px");
    [".le-bar", ".le-error", ".le-main", ".le-status"].forEach((sel, i) => expect(rule(sel)).toContain(`grid-row: ${i + 1};`));
  });
});

describe("#87 phone Layout & design colours", () => {
  const phone = css("../../../styles/phone/manage-sheet.css");
  it("draws the Sheet page row and the layout cards in the phone colour roles (light, dark and high contrast)", () => {
    for (const sel of ["html.phone .v4-sheet-row {", "html.phone .sl-phone-card {"]) {
      const line = phone.split("\n").find((l) => l.startsWith(sel)) ?? "";
      expect(line).toMatch(/background: var\(--ph-[\w-]+\)/);
      expect(line).toContain("color: var(--ph-text)");
    }
  });
});

describe("#87 toasts and announcements", () => {
  it("toasts are not live regions (the live region speaks their text once)", () => {
    render(<EditorToasts toasts={[{ id: 1, text: "Removed Skills.", tone: "info", undo: vi.fn() }, { id: 2, text: "Failed.", tone: "error" }]} onDismiss={vi.fn()} />);
    expect(screen.queryByRole("status")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.getAllByRole("button", { name: "Dismiss message" })).toHaveLength(2);
    expect(screen.getByRole("button", { name: "Undo" })).toBeTruthy();
  });
});

describe("#87 design picker semantics (§15: a menu of radio items)", () => {
  const designs: DesignSummary[] = [
    { id: "borealis", kind: "general", name: "Borealis", accent: "#7a6a3a", classId: null },
    { id: "wizard", kind: "class", name: "Wizard", accent: "#3a4a8a", classId: null },
    { id: "evoker", kind: "expansion", name: "Evoker", accent: "#8a3a3a", classId: "wizard" },
  ] as DesignSummary[];

  it("holds only radio items and labelled groups, with the note outside the menu", async () => {
    const user = userEvent.setup();
    render(<DesignPicker designs={designs} value="wizard" info={null} onChange={vi.fn()} />);
    await user.click(screen.getByRole("button", { name: /Design/ }));
    const menu = screen.getByRole("menu", { name: "Design" });
    for (const child of [...menu.children]) expect(["menuitemradio", "group"]).toContain(child.getAttribute("role"));
    for (const g of within(menu).getAllByRole("group")) {
      expect(g.getAttribute("aria-label")).toBeTruthy();
      for (const c of [...g.children]) expect(c.getAttribute("role") === "menuitemradio" || c.getAttribute("aria-hidden") === "true").toBe(true);
    }
    expect(within(menu).queryByText(/Characters made before 1.6/)).toBeNull();
    expect(screen.getByText(/Characters made before 1.6/)).toBeTruthy();
    expect(within(menu).getByRole("menuitemradio", { name: /^Wizard/ }).getAttribute("aria-checked")).toBe("true");
    expect(document.activeElement?.textContent).toMatch(/^Wizard/);
    await user.keyboard("{ArrowDown}");
    expect(document.activeElement?.textContent).toMatch(/^Evoker/);
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).toBeNull();
    expect(document.activeElement?.getAttribute("aria-expanded")).toBe("false");
  });
});

describe("#87 the editor's roles and names", () => {
  it("names every control, and every block says what it is, where it is and its size", async () => {
    const api = new MockApi({ rng: () => 0.5, sheetLayouts: true });
    api.presetSettings({ sheet: { ...(await api.getSettings()).sheet, autoGenerate: false } });
    const id = await seededId(api, "Brannoc");
    renderApp("/sheet", { api, openCharacterId: id });
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Edit layout" }));
    await screen.findByRole("group", { name: /^Vitals, column 5, row 6/ }, { timeout: EDITOR_LOAD_MS });
    const root = document.querySelector<HTMLElement>(".le-root")!;
    const scope = within(root);
    for (const role of ["button", "checkbox", "switch", "slider", "combobox", "textbox", "radio", "menuitemradio"] as const) {
      expect(scope.queryAllByRole(role, { name: "" }).map((c) => c.outerHTML.slice(0, 80))).toEqual([]);
    }
    expect(scope.getAllByRole("button").length).toBeGreaterThan(20);
    const blocks = [...root.querySelectorAll<HTMLElement>(".le-blk")];
    expect(blocks.length).toBeGreaterThan(5);
    for (const b of blocks) {
      expect(b.tabIndex).toBe(0);
      expect(b.getAttribute("aria-roledescription")).toBe("block");
      expect(b.getAttribute("aria-label")).toMatch(/^.+, column \d+, row \d+, \d+ by \d+ cells/);
    }
    expect(screen.getByTestId("le-live").getAttribute("aria-live")).toBe("assertive");
    expect(screen.getByRole("navigation", { name: "Blocks" })).toBeTruthy();
    expect(screen.getByRole("toolbar", { name: "Pages" })).toBeTruthy();
    expect(screen.getByRole("complementary", { name: "Inspector" })).toBeTruthy();
    // Enter on a block reaches its options; the heading names the block.
    act(() => blocks.find((b) => b.getAttribute("aria-label")?.startsWith("Vitals"))!.focus());
    fireEvent.keyDown(document.activeElement!, { key: "Enter" });
    await vi.waitFor(() => expect(document.activeElement?.tagName).toBe("H2"));
    expect(document.activeElement?.textContent).toBe("Vitals");
  }, 60_000);
});
