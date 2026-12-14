import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { MockApi } from "../api/mock";
import { setPhoneForTests } from "../lib/phone";
import { PHONE_LAYOUT_NOTE } from "../pages/sheet/LayoutDesignScreen";
import { renderApp, seededId } from "./utils";

// #87 (sheet layouts, hidden switch): the Sheet page's layout, design and art controls, the phone's Layout & design
// screen, and nothing new while the switch is off. The editor itself has its own tests (pages/sheet/editor).
vi.mock("../pages/sheet/editor/LayoutEditor", () => ({
  LayoutEditor: ({ onClose }: { onClose(message?: string): void }) => <button type="button" onClick={() => onClose()}>Close the layout editor</button>,
}));

afterEach(() => {
  setPhoneForTests(false);
  document.documentElement.classList.remove("phone");
});

async function openSheet(api: MockApi) {
  api.presetSettings({ sheet: { ...(await api.getSettings()).sheet, autoGenerate: false } });
  const id = await seededId(api, "Brannoc");
  renderApp("/sheet", { api, openCharacterId: id });
  await screen.findByRole("button", { name: /^(Generate Preview|Generating\.\.\.)$/ });
  return id;
}

describe("#87 Sheet page with the switch off", () => {
  it("shows no layout, design or art controls and no Edit layout button", async () => {
    await openSheet(new MockApi({ rng: () => 0.5 }));
    expect(screen.queryByRole("group", { name: "Layout and design" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Edit layout" })).toBeNull();
    expect(screen.queryByRole("slider", { name: "Art amount" })).toBeNull();
    expect(screen.queryByRole("switch", { name: "Classic" })).toBeNull();
    expect(screen.queryByText("Layout & design")).toBeNull();
  });
});

describe("#87 Sheet page with the switch on (desktop)", () => {
  it("shows the pickers, hides the art slider in Classic, and opens the editor", async () => {
    const user = userEvent.setup();
    const api = new MockApi({ rng: () => 0.5, sheetLayouts: true });
    await openSheet(api);
    const group = await screen.findByRole("group", { name: "Layout and design" });
    await within(group).findByRole("slider", { name: "Art amount" });
    expect(within(group).getByRole("button", { name: /Design \(this character\)/ }).textContent).toContain("Borealis");

    await user.click(within(group).getByRole("switch", { name: "Classic" }));
    await within(group).findByText("Classic: black and white");
    expect(within(group).queryByRole("slider")).toBeNull();
    expect((await api.listLayouts()).defaultId).toBe("builtin:classic");

    await user.click(screen.getByRole("button", { name: "Edit layout" }));
    await user.click(await screen.findByRole("button", { name: "Close the layout editor" }));
    await screen.findByRole("group", { name: "Layout and design" });
  });

  it("the preview follows the art slider while it is dragged, and the amount is kept on release (§9.9)", async () => {
    const user = userEvent.setup();
    const api = new MockApi({ rng: () => 0.5, sheetLayouts: true });
    const id = await openSheet(api);
    const render = vi.spyOn(api, "renderSheet");
    const keep = vi.spyOn(api, "setCharacterArt");
    const slider = await within(await screen.findByRole("group", { name: "Layout and design" })).findByRole("slider", { name: "Art amount" });
    // No preview on screen yet: moving the slider renders nothing.
    fireEvent.change(slider, { target: { value: "60" } });
    await new Promise((r) => setTimeout(r, 100));
    expect(render).not.toHaveBeenCalled();
    fireEvent.pointerUp(slider);
    await waitFor(() => expect(keep).toHaveBeenCalledWith({ characterId: id, amount: 60 }));

    await user.click(screen.getByRole("button", { name: "Generate Preview" }));
    await waitFor(() => expect(render).toHaveBeenCalledTimes(1));
    keep.mockClear();
    render.mockClear();
    const artOf = () => render.mock.calls.map((c) => c[0].options?.artAmount);
    fireEvent.change(slider, { target: { value: "80" } });
    await waitFor(() => expect(artOf()).toContain(80));
    fireEvent.change(slider, { target: { value: "95" } });
    await waitFor(() => expect(artOf().at(-1)).toBe(95));
    expect(keep).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Generate Preview" })).toBeTruthy(); // no busy label while dragging

    fireEvent.pointerUp(slider);
    await waitFor(() => expect(keep).toHaveBeenCalledWith({ characterId: id, amount: 95 }));
    // The preview on screen is the last one drawn while dragging: the kept amount (auto-generate is off here).
    expect(artOf().at(-1)).toBe(95);
  });

  it("names what a layout leaves out under the preview", async () => {
    const api = new MockApi({ rng: () => 0.5, sheetLayouts: true });
    await api.setDefaultLayout({ layoutId: "builtin:blank" });
    await openSheet(api);
    await screen.findByText(/^This layout leaves out: /);
  });
});

describe("#87 phone Layout & design screen (§12)", () => {
  it("picks a design and a layout, offers import, and never offers editing", async () => {
    setPhoneForTests(true);
    document.documentElement.classList.add("phone");
    const user = userEvent.setup();
    const api = new MockApi({ rng: () => 0.5, sheetLayouts: true, mobile: true });
    await openSheet(api);
    expect(screen.queryByRole("button", { name: "Edit layout" })).toBeNull();
    expect(screen.queryByRole("group", { name: "Layout and design" })).toBeNull();

    await user.click(await screen.findByRole("button", { name: /Layout & design/ }));
    const dlg = await screen.findByRole("dialog", { name: "Layout & design" });
    expect(within(dlg).getByText(PHONE_LAYOUT_NOTE)).toBeTruthy();
    expect(within(dlg).getByText(/keep the general Borealis design until you change it/)).toBeTruthy();
    await within(dlg).findByRole("slider", { name: "Art amount" });
    // The section heading says "Art amount"; the slider's own label is for screen readers only.
    expect(within(dlg).getAllByText("Art amount").filter((e) => !e.classList.contains("sr-only"))).toHaveLength(1);

    const cards = within(dlg).getByRole("radiogroup", { name: "Layouts" });
    const inUse = within(cards).getByRole("radio", { checked: true });
    expect(inUse.textContent).toContain("In use");
    // §15: the radio group is one tab stop, and the arrows move to the next layout and pick it.
    const radios = within(cards).getAllByRole("radio");
    expect(radios.filter((r) => r.tabIndex === 0)).toEqual([inUse]);
    inUse.focus();
    await user.keyboard("{ArrowDown}");
    const next = radios[(radios.indexOf(inUse) + 1) % radios.length]!;
    expect(document.activeElement).toBe(next);
    expect(next.getAttribute("aria-checked")).toBe("true");
    expect(next.tabIndex).toBe(0);
    await user.keyboard("{ArrowUp}");
    expect(document.activeElement).toBe(inUse);
    const use = within(dlg).getByRole("button", { name: "Use this layout" }) as HTMLButtonElement;
    expect(use.disabled).toBe(true);
    await user.click(within(cards).getByRole("radio", { name: /^Compact/ }));
    await user.click(use);
    await waitFor(async () => expect((await api.listLayouts()).defaultId).toBe("builtin:compact"));

    await user.click(within(dlg).getByRole("switch", { name: "Classic sheet (all characters)" }));
    await within(dlg).findByText("Classic: black and white");
    expect(within(dlg).getByRole("button", { name: "Import layout file" })).toBeTruthy();
    expect(within(dlg).queryByRole("button", { name: /Edit/ })).toBeNull();
  });

  it("imports a layout file and asks Replace or Keep both when it is already here", async () => {
    setPhoneForTests(true);
    document.documentElement.classList.add("phone");
    const user = userEvent.setup();
    const api = new MockApi({ rng: () => 0.5, sheetLayouts: true, mobile: true });
    const mine = (await api.saveLayout({ layout: await api.readLayout({ layoutId: "builtin:blank" }), saveAs: true })).layout;
    await openSheet(api);
    await user.click(await screen.findByRole("button", { name: /Layout & design/ }));
    const dlg = await screen.findByRole("dialog", { name: "Layout & design" });
    const input = dlg.querySelector('input[type="file"]') as HTMLInputElement;
    const file = new File([JSON.stringify(mine)], "mine.sheet-layout.json", { type: "application/json" });
    await user.upload(input, file);
    const ask = await screen.findByRole("dialog", { name: "Layout already here" });
    await user.click(within(ask).getByRole("button", { name: "Keep both" }));
    await waitFor(async () => expect((await api.listLayouts()).layouts.filter((l) => !l.builtin)).toHaveLength(2));
    await within(dlg).findByRole("radio", { name: new RegExp(`^${`${mine.name} (2)`.replace(/[()]/g, "\\$&")}`) });
  });
});

describe("#87 Settings > CHARACTER SHEET layout choice", () => {
  it("remembers the layout a Classic pick replaces and forgets it on a non-Classic pick", async () => {
    const { pickLayout } = await import("../pages/settings/SheetLayoutRows");
    const api = new MockApi({ sheetLayouts: true });
    const { layouts } = await api.listLayouts();
    const sheet = (await api.getSettings()).sheet;
    expect(pickLayout({ ...sheet, layout: "builtin:compact" }, "builtin:classic", layouts)).toEqual({ layout: "builtin:classic", classicReturn: "builtin:compact" });
    expect(pickLayout({ ...sheet, layout: "builtin:classic", classicReturn: "builtin:compact" }, "builtin:blank", layouts)).toEqual({ layout: "builtin:blank", classicReturn: null });
  });
});
