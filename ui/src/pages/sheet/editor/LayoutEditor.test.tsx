import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { MockApi } from "../../../api/mock";
import { renderApp, seededId } from "../../../test/utils";

// #87 layout editor (§11, §15) against the mock Api with the hidden switch on. The mock engine (api/mock/sheet-engine-mock.ts)
// measures no text: frames only, and a swap exchanges the rectangles and adapts by comfortable sizes.

const EDITOR_LOAD_MS = 20_000;

async function openEditor() {
  const api = new MockApi({ rng: () => 0.5, sheetLayouts: true });
  api.presetSettings({ sheet: { ...(await api.getSettings()).sheet, autoGenerate: false } });
  const id = await seededId(api, "Brannoc");
  renderApp("/sheet", { api, openCharacterId: id });
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Edit layout" }));
  // The editor is a lazy chunk: its first load can take a while on a busy machine.
  await screen.findByRole("toolbar", { name: "Layout editor" }, { timeout: EDITOR_LOAD_MS });
  await screen.findByRole("group", { name: /^Vitals, column 5, row 6/ }, { timeout: EDITOR_LOAD_MS });
  return { api, user };
}

const live = () => screen.getByTestId("le-live");
const block = (name: RegExp) => screen.getByRole("group", { name });
const said = (text: string) => waitFor(() => expect(live().textContent).toBe(text));

describe("#87 layout editor: keyboard and announcements", () => {
  it("refuses an overlapping move with the reason and the Alt+arrow hint, and moves into free cells", async () => {
    const { user } = await openEditor();
    act(() => block(/^Vitals,/).focus());
    await user.keyboard("{ArrowUp}");
    await said("Cannot move: overlaps Character header. Alt+arrow swaps them.");
    expect(block(/^Vitals, column 5, row 6/)).toBeTruthy();
    // Equipment sits at the bottom right; one cell left overlaps Personality.
    act(() => block(/^Equipment,/).focus());
    await user.keyboard("{ArrowLeft}");
    await said("Cannot move: overlaps Personality. Alt+arrow swaps them.");
  });

  it("Alt+arrow swaps with the neighbour as one undo step, with a 7 s Undo toast", async () => {
    const { user } = await openEditor();
    act(() => block(/^Vitals,/).focus());
    await user.keyboard("{Alt>}{ArrowDown}{/Alt}");
    await said("Swapped Vitals (fits) and Combat stats (fits).");
    expect(block(/^Vitals, column 5, row 13, 8 by 3 cells/)).toBeTruthy();
    expect(block(/^Combat stats, column 5, row 6, 8 by 7 cells/)).toBeTruthy();
    const toast = screen.getByTestId("le-toast");
    expect(toast.textContent).toContain("Swapped Vitals (fits) and Combat stats (fits).");
    await user.click(within(toast).getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(block(/^Vitals, column 5, row 6, 8 by 7 cells/)).toBeTruthy());
  });

  it("Delete removes with the spoken undo hint; Ctrl+Z and Ctrl+Shift+Z undo and redo", async () => {
    const { user } = await openEditor();
    act(() => block(/^Equipment,/).focus());
    await user.keyboard("{Delete}");
    await said("Equipment removed. Ctrl+Z to undo.");
    expect(screen.queryByRole("group", { name: /^Equipment,/ })).toBeNull();
    expect(screen.getByTestId("le-toast").textContent).toContain("Removed Equipment. Its content still shows in another block.");
    await user.keyboard("{Control>}z{/Control}");
    await waitFor(() => expect(block(/^Equipment,/)).toBeTruthy());
    await user.keyboard("{Control>}{Shift>}z{/Shift}{/Control}");
    await waitFor(() => expect(screen.queryByRole("group", { name: /^Equipment,/ })).toBeNull());
    // Ctrl+Z works at any time (§11.3): also with the focus on the page, as after a block is dragged onto the palette.
    act(() => (document.activeElement as HTMLElement | null)?.blur());
    expect(document.activeElement).toBe(document.body);
    await user.keyboard("{Control>}z{/Control}");
    await waitFor(() => expect(block(/^Equipment,/)).toBeTruthy());
  });

  it("Shift+arrow resizes and announces; Enter moves focus to the inspector", async () => {
    const { user } = await openEditor();
    act(() => block(/^Equipment,/).focus());
    await user.keyboard("{Shift>}{ArrowUp}{/Shift}");
    await said("Equipment resized at column 9, row 53. 4 by 5 cells.");
    await user.keyboard("{Enter}");
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole("heading", { name: "Equipment" })));
    expect(screen.getByText("Column 9, row 53 · 4 × 5 cells · comfortable 3 × 14 (smaller: text shrinks, then continues)")).toBeTruthy();
  });
});

describe("#87 layout editor: palette, pages and status", () => {
  it("refuses to add when the page is full, then adds on a new page at the first free spot", async () => {
    const { user } = await openEditor();
    const palette = screen.getByRole("navigation", { name: "Blocks" });
    act(() => within(palette).getByRole("button", { name: /^Add Spell list/ }).focus());
    await user.keyboard("{Enter}");
    await said("No free space of 8 by 13 cells on page 1. Add a page or make room.");
    await user.click(screen.getByRole("button", { name: "Add a page" }));
    await said("Page 6 added.");
    act(() => within(palette).getByRole("button", { name: /^Add Spell list/ }).focus());
    await user.keyboard("{Enter}");
    await said("Spell list added at column 1, row 4. 8 by 13 cells.");
    expect(screen.getByRole("button", { name: "Undo" })).toBeTruthy();
  });

  it("marks core content that is not on the sheet in the palette and the status bar", async () => {
    const { user } = await openEditor();
    act(() => block(/^Equipment,/).focus());
    expect(within(screen.getByRole("navigation", { name: "Blocks" })).getByRole("button", { name: /^Add Vitals, placed/ })).toBeTruthy();
    act(() => block(/^Vitals,/).focus());
    await user.keyboard("{Delete}");
    await waitFor(() => expect(within(screen.getByRole("navigation", { name: "Blocks" })).getByRole("button", { name: /^Add Vitals, not on sheet/ })).toBeTruthy());
    await waitFor(() => expect(screen.getByRole("contentinfo", { name: "Layout status" }).textContent).toContain("Not on the sheet: Vitals"));
  });

  it("shows how many pages print and the design in the status bar; draws no grid", async () => {
    await openEditor();
    const status = screen.getByRole("contentinfo", { name: "Layout status" });
    await waitFor(() => expect(status.textContent).toMatch(/Prints \d+ pages?/));
    expect(status.textContent).toMatch(/Design: .+/);
    expect(document.querySelector(".le-page [class*=grid]")).toBeNull();
  });
});

describe("#87 layout editor: art amount", () => {
  it("the page follows the art slider while it is dragged; the amount is kept on release (§9.9)", async () => {
    const { api } = await openEditor();
    const compose = vi.spyOn(api, "composePreview");
    const keep = vi.spyOn(api, "setCharacterArt");
    const slider = within(screen.getByRole("toolbar", { name: "Layout editor" })).getByRole("slider", { name: "Art amount" });
    const arts = () => compose.mock.calls.map((c) => c[0].look.artAmount);
    fireEvent.change(slider, { target: { value: "70" } });
    await waitFor(() => expect(arts()).toContain(70));
    fireEvent.change(slider, { target: { value: "90" } });
    await waitFor(() => expect(arts().at(-1)).toBe(90));
    expect(keep).not.toHaveBeenCalled();
    fireEvent.pointerUp(slider);
    await waitFor(() => expect(keep).toHaveBeenCalledWith(expect.objectContaining({ amount: 90 })));
  });
});

describe("#87 layout editor: saving", () => {
  it("saves a built-in as a named copy and asks before closing with unsaved changes", async () => {
    const { api, user } = await openEditor();
    const bar = screen.getByRole("toolbar", { name: "Layout editor" });
    act(() => block(/^Equipment,/).focus());
    await user.keyboard("{Delete}");
    await user.click(within(bar).getByRole("button", { name: "Close" }));
    const ask = await screen.findByRole("dialog", { name: "Unsaved changes" });
    await user.click(within(ask).getByRole("button", { name: "Cancel" }));
    await user.click(within(bar).getByRole("button", { name: "Save" }));
    const dialog = await screen.findByRole("dialog", { name: "Save layout as" });
    expect((within(dialog).getByRole("textbox") as HTMLInputElement).value).toBe("Borealis (edited)");
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await said('Saved as "Borealis (edited)" in My layouts.');
    const list = await api.listLayouts();
    expect(list.layouts.some((l) => l.name === "Borealis (edited)" && !l.builtin)).toBe(true);
    await user.click(within(bar).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("toolbar", { name: "Layout editor" })).toBeNull());
  });

  it("Export names only the file, never the folder it went to", async () => {
    const { api, user } = await openEditor();
    vi.spyOn(api, "exportLayout").mockResolvedValue({
      fileName: "Borealis.sheet-layout.json", mime: "application/json", path: "/Users/someone/Documents/Borealis.sheet-layout.json", dataBase64: null,
    });
    await user.click(within(screen.getByRole("toolbar", { name: "Layout editor" })).getByRole("button", { name: "Export" }));
    await said("Exported Borealis.sheet-layout.json.");
    expect(document.body.textContent).not.toContain("/Users/");
    expect(document.body.textContent).not.toContain("Documents");
  });

  it("a layout file the OS drops on the desktop app opens in the open editor, not only in My layouts", async () => {
    const { api } = await openEditor();
    const blank = await api.readLayout({ layoutId: "builtin:blank" });
    const dropped = { ...blank, id: "dropped-layout", name: "Dropped" };
    const b64 = btoa(JSON.stringify(dropped));
    act(() => api.dropFiles([{ name: "Dropped.sheet-layout.json", contentBase64: b64 }]));
    // Only the editor's import says this (it adopts the layout); the window-wide import would only add it to My layouts.
    await said("Imported Dropped.");
    expect((await api.listLayouts()).layouts.filter((l) => l.name === "Dropped")).toHaveLength(1);
  });
});
