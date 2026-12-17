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

/** The editor's custom properties (`--le-*`) from its stylesheet: the root's (the first definition of each). */
const VARS = Object.fromEntries([...editorCss.matchAll(/(--le-[\w-]+):\s*(#[0-9a-fA-F]{6})/g)].map((m) => [m[1]!, m[2]!]).reverse());
/** The Dark sheet theme's overrides on its page (S17, `.le-stage.dark .le-page`). */
const DARK_PAGE = editorCss.split("\n").find((l) => l.startsWith(".le-stage.dark .le-page {")) ?? "";
const DARK = Object.fromEntries([...DARK_PAGE.matchAll(/(--le-[\w-]+|background):\s*(#[0-9a-fA-F]{6})/g)].map((m) => [m[1]!, m[2]!]));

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
  const column = "#161616";
  const pane = "#131313";
  const pop = VARS["--le-pop"]!;
  const bar = "#1d1d20";
  const page = "#ffffff";
  const cases: [string, string, string][] = [
    ["body text in the pop-ups", VARS["--le-body"]!, pop],
    ["muted text in the pop-ups", VARS["--le-muted"]!, pop],
    ["the status line in the left column", colour(".le-status", "color"), column],
    ["the bar's buttons", VARS["--le-text"]!, bar],
    ["the fit when it fits", VARS["--le-ok"]!, pop],
    ["the fit when entries continue", VARS["--le-warn"]!, pop],
    ["the fit when the block is too small", VARS["--le-bad"]!, pop],
    ["the line above a continuation page", colour(".le-gap", "color"), pane],
    ["page numbers in the rail", colour(".le-rt", "color"), pane],
    ["the ↪ chip on a block", colour(".le-chip-cont", "color"), colour(".le-chip-cont", "background")],
    ["block kinds drawn on the page", colour(".le-blk-kind", "color"), page],
    ["block kinds drawn on the Dark page (S17)", DARK["--le-ink-2"]!, DARK.background!],
    ["block titles drawn on the Dark page (S17)", DARK["--le-ink"]!, DARK.background!],
    ["\"on the sheet\" in Add block", colour(".le-mk", "color"), pop],
  ];
  it.each(cases)("%s", (_, fg, bg) => {
    expect(contrast(fg, bg)).toBeGreaterThanOrEqual(4.5);
  });

  it("uses gold only for the selection, focus, handles, drag ghosts and the preview page's own controls", () => {
    const allowed = /:focus|\.sel\b|\.le-h\b|\.le-ghost|\.act\b|\.le-sw|range|\.le-rng|::?after/;
    const uses = editorCss.split("\n").filter((l) => l.includes("var(--gold)")).map((l) => l.slice(0, l.indexOf("{")).trim());
    expect(uses.filter((sel) => !allowed.test(sel))).toEqual([]);
  });
});

describe("#87 reduced motion and focus (§15)", () => {
  it("has no animations, and the app turns every transition off for reduced motion", () => {
    expect(editorCss).not.toMatch(/animation\s*:/);
    expect(pickersCss).not.toMatch(/animation\s*:/);
    const reduced = /@media \(prefers-reduced-motion: reduce\) \{[^}]*transition-duration: 0\.01ms !important;/.exec(tokensCss);
    expect(reduced).not.toBeNull();
  });

  it("draws a 2 px gold focus ring on blocks at every zoom, and the same ring for the selection", () => {
    expect(rule(".le-blk:focus-visible")).toContain("outline: calc(2px / var(--le-scale, 1)) solid var(--gold)");
    expect(rule(".le-blk.sel")).toContain("outline: calc(2px / var(--le-scale, 1)) solid var(--gold)");
    expect(editorCss).not.toMatch(/^\.le-blk:focus \{ outline: none; \}/m);
  });
});

describe("#87 editor frame (§11 redesign)", () => {
  it("is no full-window takeover: it lives in the Sheet page's grid, inside the app's chrome", () => {
    expect(editorCss).not.toMatch(/position:\s*fixed;\s*inset:\s*0/);
    expect(rule(".le-scroll")).toContain("overflow: auto");
    expect(rule(".le-scroll")).toContain("scrollbar-gutter: stable");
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
    const api = new MockApi({ rng: () => 0.5 });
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
    const blocks = [...root.querySelectorAll<HTMLElement>(".le-blk")];
    expect(blocks.length).toBeGreaterThan(5);
    for (const b of blocks) {
      expect(b.tabIndex).toBe(0);
      expect(b.getAttribute("aria-roledescription")).toBe("block");
      expect(b.getAttribute("aria-label")).toMatch(/^.+, column \d+, row \d+, \d+ by \d+ cells/);
    }
    expect(screen.getByTestId("le-live").getAttribute("aria-live")).toBe("assertive");
    expect(root.querySelector(".le-status")?.getAttribute("role")).toBe("status");
    expect(screen.getByRole("complementary", { name: "Layout editor" })).toBeTruthy();
    expect(screen.getByRole("navigation", { name: "Pages" })).toBeTruthy();
    // No aria-haspopup (WB-26): the buttons say open or closed with aria-expanded and name what they open.
    expect(screen.getByRole("button", { name: "Add block" }).getAttribute("aria-expanded")).toBe("false");
    await user.click(screen.getByRole("button", { name: "Layout menu" }));
    expect(document.getElementById(screen.getByRole("button", { name: "Layout menu" }).getAttribute("aria-controls")!)?.getAttribute("role")).toBe("menu");
    await user.keyboard("{Escape}");
    // Enter on a block puts the focus on its bar, a toolbar named after the block, with More as a disclosure.
    act(() => blocks.find((b) => b.getAttribute("aria-label")?.startsWith("Vitals"))!.focus());
    fireEvent.keyDown(document.activeElement!, { key: "Enter" });
    const bar = await screen.findByRole("toolbar", { name: "Vitals" });
    await vi.waitFor(() => expect(bar.contains(document.activeElement)).toBe(true));
    expect(within(bar).getByRole("button", { name: "More options for Vitals" }).getAttribute("aria-expanded")).toBe("false");
    // Add block: a combobox driving a listbox of grouped options; placed single-use blocks are aria-disabled.
    await user.click(screen.getByRole("button", { name: "Add block" }));
    const box = screen.getByRole("combobox", { name: "Search blocks" });
    expect(box.getAttribute("aria-controls")).toBe(screen.getByRole("listbox", { name: "Blocks" }).id);
    expect(document.getElementById(box.getAttribute("aria-activedescendant")!)?.getAttribute("role")).toBe("option");
    await user.keyboard("{End}");
    expect(document.getElementById(box.getAttribute("aria-activedescendant")!)?.getAttribute("aria-selected")).toBe("true");
  }, 60_000);
});

/* ---------- 1.6 pass (specs/sheet-layout-editor/a11y-pass-1.6.md) ---------- */

const sheetCss = css("../sheet.css");

/** A colour token (`--name: #rrggbb`) of a theme block of tokens.css: the default (dark) root or the light theme. */
function token(name: string, theme: "dark" | "light"): string {
  const start = theme === "dark" ? tokensCss.indexOf(":root {") : tokensCss.indexOf(':root[data-theme="light"] {');
  const block = tokensCss.slice(start, tokensCss.indexOf("}", start));
  const m = new RegExp(`${name}:\\s*(#[0-9a-fA-F]{6})`).exec(block);
  if (!m) throw new Error(`no ${name} in the ${theme} theme`);
  return m[1]!;
}

/** The declarations of one exact selector in a stylesheet. */
function ruleIn(sheet: string, selector: string): string {
  const at = sheet.split("\n").find((l) => l.startsWith(`${selector} {`));
  if (!at) throw new Error(`no rule ${selector}`);
  return at;
}

describe("#87 1.6 accessibility pass: the editor's own colours win, menus show the focus ring", () => {
  it("inherits the text colour only with no specificity, so the bar, the rail and the toasts' × keep their own colours", () => {
    // `.le-root button { color: inherit }` outranked `.le-barb` / `.le-rt`: the rail's numbers were the page's text colour,
    // #242425 on the dark pane (1.1:1) in the light app theme, and the bar's arrangement the same on the dark bar.
    expect(editorCss).toContain(":where(.le-root) :is(button, input, textarea) { color: inherit; }");
    expect(editorCss).not.toMatch(/^\.le-root button[^{]*\{[^}]*color: inherit/m);
    expect(rule(".le-barb")).toContain("color: var(--le-text)");
    expect(rule(".le-rt")).toContain("color: var(--le-muted)");
  });

  it("rings a focused menu item in gold, at least 3:1 on the menu in both themes (the highlight alone is 1.2:1)", () => {
    expect(rule(".le-root .aur-menu-item:focus-visible")).toContain("box-shadow: inset 0 0 0 2px var(--gold)");
    expect(contrast(token("--gold", "dark"), VARS["--le-pop"]!)).toBeGreaterThanOrEqual(3);
    expect(contrast(token("--gold", "light"), token("--menu-bg", "light"))).toBeGreaterThanOrEqual(3);
  });

  it("marks the pressed choice of a segmented control with an outline at least 3:1 against the others", () => {
    const pressed = rule('.le-seg button[aria-pressed="true"]');
    expect(pressed).toContain("box-shadow: inset 0 0 0 1px var(--le-muted)");
    expect(contrast(VARS["--le-muted"]!, "#1e1e1f")).toBeGreaterThanOrEqual(3);
  });
});

describe("#87 1.6 accessibility pass: the Sheet page and the editor in the app's light theme", () => {
  const themes = ["dark", "light"] as const;

  it.each(themes)("draws the Sheet page's buttons and the pickers from theme roles, text at 4.5:1 (%s)", (theme) => {
    // Hard-coded #242425 fills under the light theme's #242425 text made them blank boxes.
    expect(ruleIn(sheetCss, ".sh-btn")).toContain("background: var(--light-2)");
    expect(ruleIn(pickersCss, ".sl-pick-btn")).toContain("background: var(--light-2)");
    expect(contrast(token("--text-body", theme), token("--light-2", theme))).toBeGreaterThanOrEqual(4.5);
    expect(contrast(token("--text-body", theme), token("--light-3", theme))).toBeGreaterThanOrEqual(4.5);
  });

  it("keeps the pickers' secondary text at 4.5:1 on their pop-up in both themes", () => {
    expect(ruleIn(pickersCss, ".sl-pop-sec")).toContain("color: var(--sl-muted)");
    expect(ruleIn(pickersCss, ".sl-pop-text small")).toContain("color: var(--sl-muted)");
    const dark = /\.sl-pop \{ --sl-muted: (#[0-9a-f]{6});[^}]*background: (#[0-9a-f]{6})/.exec(pickersCss);
    expect(contrast(dark![1]!, dark![2]!)).toBeGreaterThanOrEqual(4.5);
    const light = ruleIn(pickersCss, ':root[data-theme="light"] .sl-pop');
    expect(light).toContain("--sl-muted: var(--text-muted)");
    expect(light).toContain("background: var(--menu-bg)");
    expect(contrast(token("--text-muted", "light"), token("--menu-bg", "light"))).toBeGreaterThanOrEqual(4.5);
    expect(contrast(token("--text-body", "light"), token("--menu-bg", "light"))).toBeGreaterThanOrEqual(4.5);
  });

  it("gives the In use badge white text on the light theme's gold", () => {
    expect(ruleIn(pickersCss, ':root[data-theme="light"] .sl-badge')).toContain("color: #fff");
    expect(contrast("#ffffff", token("--gold", "light"))).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#111111", token("--gold", "dark"))).toBeGreaterThanOrEqual(4.5);
  });

  it("draws the editor column's own text and buttons in the light theme's roles on its white column", () => {
    const white = token("--bg", "light");
    expect(ruleIn(editorCss, ':root[data-theme="light"] .le-status')).toContain("color: var(--text-muted)");
    expect(contrast(token("--text-muted", "light"), white)).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#b42318", white)).toBeGreaterThanOrEqual(4.5);
    expect(editorCss).toContain(':root[data-theme="light"] .le-btns .le-done { background: var(--light-3); color: var(--text); }');
    expect(contrast(token("--text", "light"), token("--light-3", "light"))).toBeGreaterThanOrEqual(4.5);
  });
});
