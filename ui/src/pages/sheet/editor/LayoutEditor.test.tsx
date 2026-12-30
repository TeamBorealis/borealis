import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { MockApi } from "../../../api/mock";
import { renderApp, seededId } from "../../../test/utils";
import { cellRectPt, paperGeometry } from "./geometry";

// #87 layout editor (§11 redesign, §11.2, §11.3, §15) against the mock Api. The mock engine
// (api/mock/sheet-engine-mock.ts) measures no text: frames only, and a swap exchanges the rectangles and adapts by
// comfortable sizes. The editor is the Sheet page with the sheet made editable: the left column keeps the layout, Classic,
// design and art controls, and swaps the buttons for Add block, undo, redo and Done.

const EDITOR_LOAD_MS = 20_000;

async function openEditor() {
  const api = new MockApi({ rng: () => 0.5 });
  api.presetSettings({ sheet: { ...(await api.getSettings()).sheet, autoGenerate: false } });
  const id = await seededId(api, "Brannoc");
  renderApp("/sheet", { api, openCharacterId: id });
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Edit layout" }));
  // The editor is a lazy chunk: its first load can take a while on a busy machine.
  await screen.findByRole("complementary", { name: "Layout editor" }, { timeout: EDITOR_LOAD_MS });
  await screen.findByRole("group", { name: /^Vitals, column 5, row 6/ }, { timeout: EDITOR_LOAD_MS });
  return { api, user, id };
}

const live = () => screen.getByTestId("le-live");
const block = (name: RegExp) => screen.getByRole("group", { name });
const said = (text: string) => waitFor(() => expect(live().textContent).toBe(text));
const column = () => screen.getByRole("complementary", { name: "Layout editor" });
const status = () => document.querySelector<HTMLElement>(".le-status")!;

async function menu(user: ReturnType<typeof userEvent.setup>, item: RegExp | string) {
  await user.click(screen.getByRole("button", { name: "Layout menu" }));
  await user.click(within(screen.getByRole("menu", { name: "Layout menu" })).getByRole("menuitem", { name: item }));
}

async function addBlock(user: ReturnType<typeof userEvent.setup>, search: string) {
  await user.click(screen.getByRole("button", { name: "Add block" }));
  const box = screen.getByRole("combobox", { name: "Search blocks" });
  await user.type(box, search);
  await user.keyboard("{Enter}");
}

describe("#87 layout editor: the preview page's chrome", () => {
  it("keeps the app's tabs and the Sheet page's left column; the old toolbar, palette, strip and inspector are gone", async () => {
    await openEditor();
    expect(screen.getByRole("navigation", { name: "Main" })).toBeTruthy();
    expect(within(column()).getByRole("heading", { name: "Edit layout" })).toBeTruthy();
    const look = within(column()).getByRole("group", { name: "Layout and design" });
    expect(within(look).getByRole("button", { name: /Layout \(all characters\)/ })).toBeTruthy();
    expect(within(look).getByRole("switch", { name: "Classic" })).toBeTruthy();
    expect(within(look).getByRole("slider", { name: "Art amount" })).toBeTruthy();
    for (const name of ["Add block", "Undo", "Redo", "Done", "Layout menu"]) expect(screen.getByRole("button", { name })).toBeTruthy();
    expect(screen.queryByRole("toolbar", { name: "Layout editor" })).toBeNull();
    expect(screen.queryByRole("navigation", { name: "Blocks" })).toBeNull();
    expect(screen.queryByRole("complementary", { name: "Inspector" })).toBeNull();
    expect(document.querySelector(".le-page [class*=grid]")).toBeNull();
    expect(document.querySelector(".le-tag, .le-xdel, .le-badge")).toBeNull();
  });

  it("stacks every page with a rail numbered in print order, and says how many pages print", async () => {
    const { user } = await openEditor();
    const rail = screen.getByRole("navigation", { name: "Pages" });
    const thumbs = within(rail).getAllByRole("button");
    expect(thumbs.map((b) => b.getAttribute("aria-label"))).toEqual(["Page 1", "Page 2", "Page 3", "Page 4", "Page 5"]);
    expect(thumbs[0]!.getAttribute("aria-current")).toBe("page");
    expect(document.querySelectorAll(".le-page")).toHaveLength(5);
    await waitFor(() => expect(status().textContent).toMatch(/^Prints \d+ (pages|sheet pages \+ \d+ card pages?)/));
    expect(status().textContent).not.toMatch(/Design:/);
    await user.click(thumbs[2]!);
    expect(within(rail).getByRole("button", { name: "Page 3" }).getAttribute("aria-current")).toBe("page");
    // The page items open on a thumbnail with Shift+F10, for that page.
    act(() => within(rail).getByRole("button", { name: "Page 3" }).focus());
    await user.keyboard("{Shift>}{F10}{/Shift}");
    const items = within(screen.getByRole("menu", { name: "Page 3" }));
    expect(items.getByRole("menuitem", { name: "Move this page earlier" }).hasAttribute("disabled")).toBe(false);
    await user.click(items.getByRole("menuitem", { name: "Duplicate this page" }));
    await said("Page 3 duplicated as page 4.");
  });
});

describe("#87 layout editor: keyboard and announcements", () => {
  it("refuses an overlapping move with the reason and the Alt+arrow hint, and moves into free cells", async () => {
    const { user } = await openEditor();
    act(() => block(/^Vitals,/).focus());
    await user.keyboard("{ArrowUp}");
    await said("Cannot move: overlaps Character header. Alt+arrow swaps them.");
    expect(block(/^Vitals, column 5, row 6/)).toBeTruthy();
    act(() => block(/^Equipment, column 9, row 53/).focus());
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
    act(() => block(/^Equipment, column 9, row 53/).focus());
    await user.keyboard("{Delete}");
    await said("Equipment removed. Ctrl+Z to undo.");
    expect(screen.queryByRole("group", { name: /^Equipment, column 9, row 53/ })).toBeNull();
    expect(screen.getByTestId("le-toast").textContent).toContain("Removed Equipment. Its content still shows in another block.");
    await user.keyboard("{Control>}z{/Control}");
    await waitFor(() => expect(block(/^Equipment, column 9, row 53/)).toBeTruthy());
    await user.keyboard("{Control>}{Shift>}z{/Shift}{/Control}");
    await waitFor(() => expect(screen.queryByRole("group", { name: /^Equipment, column 9, row 53/ })).toBeNull());
    // Ctrl+Z works at any time (§11.3): also with nothing focused, as after a block is dragged onto the left column.
    act(() => (document.activeElement as HTMLElement | null)?.blur());
    expect(document.activeElement).toBe(document.body);
    await user.keyboard("{Control>}z{/Control}");
    await waitFor(() => expect(block(/^Equipment, column 9, row 53/)).toBeTruthy());
    // The undo and redo icons do the same.
    await user.click(within(column()).getByRole("button", { name: "Redo" }));
    await said("Redone.");
  });

  it("Shift+arrow resizes and announces; Enter puts the focus on the block's bar, Esc goes back", async () => {
    const { user } = await openEditor();
    act(() => block(/^Equipment, column 9, row 53/).focus());
    await user.keyboard("{Shift>}{ArrowUp}{/Shift}");
    await said("Equipment resized at column 9, row 53. 4 by 5 cells.");
    await user.keyboard("{Enter}");
    const bar = screen.getByRole("toolbar", { name: "Equipment" });
    await waitFor(() => expect(document.activeElement).toBe(within(bar).getAllByRole("button")[0]));
    expect(within(bar).getByRole("button", { name: "Remove Equipment" })).toBeTruthy();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(document.activeElement).toBe(block(/^Equipment, column 9, row 53/)));
  });

  it("zooms with Ctrl and + / − / 0, and ? lists the shortcuts", async () => {
    const { user } = await openEditor();
    const scale = () => (document.querySelector<HTMLElement>(".le-page")!.style.transform);
    act(() => block(/^Vitals,/).focus());
    await user.keyboard("{Control>}={/Control}");
    await waitFor(() => expect(scale()).toBe("scale(1.25)"));
    await user.keyboard("{Control>}-{/Control}");
    await waitFor(() => expect(scale()).toBe("scale(1)"));
    await user.keyboard("?");
    expect(await screen.findByRole("dialog", { name: "Keyboard shortcuts" })).toBeTruthy();
  });
});

describe("#87 layout editor: the block's bar and More", () => {
  it("clicking a block shows its bar; More holds the fit, text size, frame, title and when empty", async () => {
    const { user } = await openEditor();
    await user.click(block(/^Skills,/));
    const bar = screen.getByRole("toolbar", { name: "Skills" });
    const more = within(bar).getByRole("button", { name: "More options for Skills" });
    expect(more.getAttribute("aria-expanded")).toBe("false");
    await user.click(more);
    const panel = within(screen.getByRole("group", { name: "More options for Skills" }));
    expect(panel.getByRole("group", { name: "Order" })).toBeTruthy();
    expect(panel.getByRole("slider", { name: "Base text size" })).toBeTruthy();
    expect(panel.getByRole("switch", { name: "Shrink to fit" })).toBeTruthy();
    expect(panel.getByRole("textbox", { name: "Title" })).toBeTruthy();
    await user.click(panel.getByRole("button", { name: "Card" }));
    await waitFor(() => expect(panel.getByRole("button", { name: "Card" }).getAttribute("aria-pressed")).toBe("true"));
    expect(within(column()).getByRole("button", { name: "Undo" }).hasAttribute("disabled")).toBe(false);
    await user.click(panel.getByRole("button", { name: "Leave blank" }));
    await waitFor(() => expect(panel.getByRole("button", { name: "Leave blank" }).getAttribute("aria-pressed")).toBe("true"));
  });

  // B-240 (real-app check 1.6): More was closed only by Esc with the focus in the bar; a click outside left it open.
  it("More closes on its toggle, on a click outside the bar, and on Esc while the focus is not in the bar", async () => {
    const { user } = await openEditor();
    await user.click(block(/^Skills,/));
    const bar = screen.getByRole("toolbar", { name: "Skills" });
    const toggle = within(bar).getByRole("button", { name: "More options for Skills" });
    const panel = () => screen.queryByRole("group", { name: "More options for Skills" });

    await user.click(toggle);
    expect(panel()).toBeTruthy();
    await user.click(toggle);
    expect(panel()).toBeNull();
    expect(toggle.getAttribute("aria-expanded")).toBe("false");

    // A click inside the panel keeps it; one outside the bar (the left column) closes it, and the block stays selected.
    await user.click(toggle);
    await user.click(within(panel()!).getByRole("button", { name: "Card" }));
    expect(panel()).toBeTruthy();
    await user.click(within(column()).getByRole("heading", { name: "Edit layout" }));
    expect(panel()).toBeNull();
    expect(screen.getByRole("toolbar", { name: "Skills" })).toBeTruthy();

    // WebKit leaves the focus where it was when a button is clicked: Esc from there closes More, and the focus goes to the toggle.
    await user.click(toggle);
    act(() => (document.activeElement as HTMLElement | null)?.blur());
    expect(document.activeElement).toBe(document.body);
    await user.keyboard("{Escape}");
    expect(panel()).toBeNull();
    expect(document.activeElement).toBe(toggle);
    expect(screen.getByRole("toolbar", { name: "Skills" })).toBeTruthy();
  });

  it("the arrangement menu marks the engine's measured better fit for the block (§11.2.8)", async () => {
    const { api, user, id } = await openEditor();
    const cat = await api.layoutCatalogue();
    const skills = cat.kinds.find((k) => k.id === "skills")!;
    const other = skills.arrangements[skills.arrangements.length - 1]!;
    const better = vi.spyOn(api, "betterArrangement").mockResolvedValue(other.id);
    await user.click(block(/^Skills,/));
    const bar = within(screen.getByRole("toolbar", { name: "Skills" }));
    await waitFor(() => expect(better).toHaveBeenCalledWith(expect.objectContaining({ characterId: id, page: 0, block: expect.any(String) })));
    await user.click(bar.getByRole("button", { name: /^Arrangement: / }));
    const items = within(screen.getByRole("menu", { name: "Arrangement" })).getAllByRole("menuitemradio");
    expect(items[0]?.textContent).toContain(`${other.name} (fits better)`);
    expect(items.filter((i) => i.textContent?.includes("(fits better)"))).toHaveLength(1);
  });

  it("the arrangement menu marks nothing when the engine finds no better fit", async () => {
    const { api, user } = await openEditor();
    vi.spyOn(api, "betterArrangement").mockResolvedValue(null);
    await user.click(block(/^Skills,/));
    const bar = within(screen.getByRole("toolbar", { name: "Skills" }));
    await user.click(bar.getByRole("button", { name: /^Arrangement: / }));
    const items = within(screen.getByRole("menu", { name: "Arrangement" })).getAllByRole("menuitemradio");
    expect(items.some((i) => i.textContent?.includes("(fits better)"))).toBe(false);
  });

  it("picks an arrangement from the bar, announced; the bin removes the block", async () => {
    const { user } = await openEditor();
    await user.click(block(/^Skills,/));
    const bar = within(screen.getByRole("toolbar", { name: "Skills" }));
    await user.click(bar.getByRole("button", { name: /^Arrangement: / }));
    const list = within(screen.getByRole("menu", { name: "Arrangement" }));
    const other = list.getAllByRole("menuitemradio").find((m) => m.getAttribute("aria-checked") === "false")!;
    const label = other.textContent!.replace(" (fits better)", "");
    await user.click(other);
    await said(`Arrangement: ${label}.`);
    await user.click(bar.getByRole("button", { name: "Remove Skills" }));
    await said("Skills removed. Ctrl+Z to undo.");
  });
});

describe("#87 layout editor: Add block and pages", () => {
  it("refuses to add when the page is full, then adds on a new page at the first free spot", async () => {
    const { user } = await openEditor();
    await addBlock(user, "Spell list");
    await said("No free space of 8 by 13 cells on page 1. Add a page or make room.");
    await menu(user, "Add a page");
    await said("Page 6 added.");
    await addBlock(user, "Spell list");
    await said("Spell list added at column 1, row 4. 8 by 13 cells.");
    expect(document.activeElement).toBe(block(/^Spell list, column 1, row 4/));
  });

  it("lists missing core content at the top and placed blocks as on the sheet; the status line names what is missing", async () => {
    const { user } = await openEditor();
    await user.click(screen.getByRole("button", { name: "Add block" }));
    expect(screen.getByRole("option", { name: "Vitals, on the sheet" }).getAttribute("aria-disabled")).toBeNull();
    await user.keyboard("{Escape}");
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Add block" }));
    act(() => block(/^Vitals,/).focus());
    await user.keyboard("{Delete}");
    await waitFor(() => expect(status().textContent).toContain("Not on the sheet: Vitals"));
    await user.click(screen.getByRole("button", { name: "Add block" }));
    const groups = within(screen.getByRole("listbox", { name: "Blocks" })).getAllByRole("group");
    expect(groups[0]!.textContent).toMatch(/^Not on the sheet/);
    expect(within(groups[0]!).getByRole("option", { name: "Vitals" })).toBeTruthy();
  });

  it("a block that is on the sheet can be added again (#142)", async () => {
    const { user } = await openEditor();
    await menu(user, "Add a page");
    await said("Page 6 added.");
    await addBlock(user, "Skills");
    await waitFor(() => expect(live().textContent).toMatch(/^Skills added at column 1, row 4\./));
    await waitFor(() => expect(document.activeElement).toBe(block(/^Skills, column 1, row 4/)));
    expect(screen.getByRole("toolbar", { name: "Skills" })).toBeTruthy();
  });
});

describe("#87 layout editor: art amount", () => {
  it("the page follows the art slider while it is dragged; the amount is kept on release (§9.9)", async () => {
    const { api } = await openEditor();
    const compose = vi.spyOn(api, "composePreview");
    const keep = vi.spyOn(api, "setCharacterArt");
    const slider = within(column()).getByRole("slider", { name: "Art amount" });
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
  it('Done saves a built-in as "<name> (edited)" with no name prompt, puts it in use and goes back to the preview', async () => {
    const { api, user } = await openEditor();
    act(() => block(/^Equipment, column 9, row 53/).focus());
    await user.keyboard("{Delete}");
    expect(screen.getByRole("button", { name: /Layout \(all characters\)/ }).textContent).toContain("Borealis");
    expect(screen.getByText("(unsaved changes)")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Done" }));
    await screen.findByRole("button", { name: "Edit layout" });
    expect(screen.queryByRole("dialog")).toBeNull();
    const list = await api.listLayouts();
    const edited = list.layouts.find((l) => l.name === "Borealis (edited)" && !l.builtin);
    expect(edited).toBeTruthy();
    expect(list.defaultId).toBe(edited!.id);
    expect(await screen.findByText('Saved "Borealis (edited)". Every character\'s sheet uses it.')).toBeTruthy();
  });

  it("Done with nothing changed just goes back", async () => {
    const { api, user } = await openEditor();
    const save = vi.spyOn(api, "saveLayout");
    await user.click(screen.getByRole("button", { name: "Done" }));
    await screen.findByRole("button", { name: "Edit layout" });
    expect(save).not.toHaveBeenCalled();
  });

  it("Save as asks for a name and puts the copy in use; Discard changes is one undo step", async () => {
    const { api, user } = await openEditor();
    act(() => block(/^Equipment, column 9, row 53/).focus());
    await user.keyboard("{Delete}");
    await menu(user, "Discard changes");
    await said("Changes discarded. Ctrl+Z to undo.");
    expect(block(/^Equipment, column 9, row 53/)).toBeTruthy();
    await user.click(within(column()).getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(screen.queryByRole("group", { name: /^Equipment, column 9, row 53/ })).toBeNull());
    await menu(user, "Save as...");
    const dialog = await screen.findByRole("dialog", { name: "Save layout as" });
    expect((within(dialog).getByRole("textbox") as HTMLInputElement).value).toBe("Borealis (edited)");
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await said('Saved as "Borealis (edited)" in My layouts.');
    const list = await api.listLayouts();
    expect(list.layouts.find((l) => l.id === list.defaultId)?.name).toBe("Borealis (edited)");
  });

  it("leaving by a tab with unsaved changes asks first", async () => {
    const { user } = await openEditor();
    act(() => block(/^Equipment, column 9, row 53/).focus());
    await user.keyboard("{Delete}");
    await user.click(within(screen.getByRole("navigation", { name: "Main" })).getByRole("link", { name: "Build" }));
    const ask = await screen.findByRole("dialog", { name: "Unsaved changes" });
    await user.click(within(ask).getByRole("button", { name: "Cancel" }));
    expect(column()).toBeTruthy();
    await user.click(within(screen.getByRole("navigation", { name: "Main" })).getByRole("link", { name: "Build" }));
    await user.click(within(await screen.findByRole("dialog", { name: "Unsaved changes" })).getByRole("button", { name: "Discard changes" }));
    await waitFor(() => expect(screen.queryByRole("complementary", { name: "Layout editor" })).toBeNull());
  });

  it("picking a layout in the editor puts it in use for every character, as on the preview page", async () => {
    const { api, user } = await openEditor();
    await user.click(screen.getByRole("button", { name: /Layout \(all characters\)/ }));
    await user.click(screen.getByRole("option", { name: /^Compact/ }));
    await waitFor(async () => expect((await api.listLayouts()).defaultId).toBe("builtin:compact"));
    await said('Every character\'s sheet now uses "Compact (one page)".');
  });

  it("Compact: a flexed block is outlined where it printed; resizing it still edits its cells (§7 rule 12)", async () => {
    const { user } = await openEditor();
    await user.click(screen.getByRole("button", { name: /Layout \(all characters\)/ }));
    await user.click(screen.getByRole("option", { name: /^Compact/ }));
    const spells = () => screen.getByRole("group", { name: /column 9, row 26, 4 by 2\d cells/ });
    await waitFor(() => expect(spells()).toBeTruthy());
    const g = paperGeometry(document.querySelector<HTMLElement>(".le-page")!.dataset.paper === "a4" ? "a4" : "letter");
    const drawn = () => ({ top: parseFloat(spells().style.top), height: parseFloat(spells().style.height) });
    // Designed at rows 25-47; the mock gives its last 4 rows to the features block under it, as the engine's flex does.
    const printed = cellRectPt(g, { x: 8, y: 25, w: 4, h: 19 });
    await waitFor(() => expect(drawn().height).toBeCloseTo(printed.h, 3));
    expect(drawn().top).toBeCloseTo(printed.y, 3);
    const more = screen.getByRole("group", { name: /column 9, row 49, 4 by 2 cells/ });
    expect(parseFloat(more.style.top)).toBeCloseTo(cellRectPt(g, { x: 8, y: 44, w: 4, h: 6 }).y, 3);
    act(() => spells().focus());
    await user.keyboard("{Shift>}{ArrowUp}{/Shift}");
    await waitFor(() => expect(live().textContent).toMatch(/resized at column 9, row 26\. 4 by 22 cells\.$/));
    expect(spells().getAttribute("aria-label")).toMatch(/4 by 22 cells/);
    // A row now lies between it and the features block under it, so no edge moves: both print at their cells again.
    await waitFor(() => expect(drawn().height).toBeCloseTo(cellRectPt(g, { x: 8, y: 25, w: 4, h: 22 }).h, 3));
    const after = screen.getByRole("group", { name: /column 9, row 49, 4 by 2 cells/ });
    expect(parseFloat(after.style.top)).toBeCloseTo(cellRectPt(g, { x: 8, y: 48, w: 4, h: 2 }).y, 3);
  });

  it("Export names only the file, never the folder it went to", async () => {
    const { api, user } = await openEditor();
    vi.spyOn(api, "exportLayout").mockResolvedValue({
      fileName: "Borealis.sheet-layout.json", mime: "application/json", path: "/Users/someone/Documents/Borealis.sheet-layout.json", dataBase64: null,
    });
    await menu(user, "Export...");
    await said("Exported Borealis.sheet-layout.json.");
    expect(document.body.textContent).not.toContain("/Users/");
    expect(document.body.textContent).not.toContain("Documents");
  });

  it("Import... opens the layout-file picker (in the layout folder) and opens the picked file", async () => {
    const { api, user } = await openEditor();
    const blank = await api.readLayout({ layoutId: "builtin:blank" });
    api.picks.contents.set("/home/me/Documents/Table Night.sheet-layout.json", btoa(JSON.stringify({ ...blank, id: "table-night", name: "Table Night" })));
    const pick = vi.spyOn(api, "pickPath");
    await menu(user, "Import...");
    await said("Imported Table Night.");
    expect(pick).toHaveBeenCalledWith({ purpose: "layout-file" });
    expect(screen.queryByLabelText("Import a layout file")).toBeNull();
  });

  it("a cancelled Import... changes nothing", async () => {
    const { api, user } = await openEditor();
    api.picks.next = null;
    const take = vi.spyOn(api, "takePickedFiles");
    await menu(user, "Import...");
    await waitFor(() => expect(api.picks.next).toBeUndefined());
    expect(take).not.toHaveBeenCalled();
  });

  it("a layout file the OS drops on the desktop app opens in the open editor and is put in use", async () => {
    const { api } = await openEditor();
    const blank = await api.readLayout({ layoutId: "builtin:blank" });
    const dropped = { ...blank, id: "dropped-layout", name: "Dropped" };
    const b64 = btoa(JSON.stringify(dropped));
    act(() => api.dropFiles([{ name: "Dropped.sheet-layout.json", contentBase64: b64 }]));
    // Only the editor's import says this (it adopts the layout); the window-wide import would only add it to My layouts.
    await said("Imported Dropped.");
    expect((await api.listLayouts()).layouts.filter((l) => l.name === "Dropped")).toHaveLength(1);
    await waitFor(async () => {
      const list = await api.listLayouts();
      expect(list.layouts.find((l) => l.id === list.defaultId)?.name).toBe("Dropped");
    });
  });
});
