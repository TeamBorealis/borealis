import { describe, expect, test } from "vitest";
import type { ComposedPreview, UnplacedBlockInfo } from "../../../api/contract";
import { CAT, blk, makeLayout, report, threePages } from "./__fixtures__/layout";
import { addGroups, flatOptions, kindMark } from "./addBlockModel";
import { arrangementEntries } from "./BlockBar";
import { continuesOn } from "./previewPages";
import { shortcutRows } from "./EditorDialogs";
import { layoutMenuEntries, pageEntries, type LayoutMenuActions } from "./layoutMenu";
import { editedName } from "./NameDialog";
import { gapLine, railLabel, stackPages } from "./pageStack";
import type { MenuEntry, MenuItem } from "./PopupMenu";
import { continuesText, pageList, printsText, statusLine } from "./statusLine";
import { leavesSheet, linkRoute } from "./useLeaveGuard";
import { fitScale, pinchZoom, stepZoom, zoomKey, zoomLabel } from "./zoom";

// #87 §11 redesign: the pure parts of the editor that looks like the Sheet preview page.

const items = (entries: MenuEntry[]): MenuItem[] => entries.filter((e): e is MenuItem => !("separator" in e));

describe("stacked pages and the rail", () => {
  test("pages stack in print order, each continuation after its page; a page that did not print has no number", () => {
    const { layout, preview } = threePages();
    const stack = stackPages(preview, layout);
    expect(stack.map((p) => [p.kind, p.index, p.number, p.from])).toEqual([
      ["designed", 0, 1, null], ["continuation", 0, 2, 1], ["designed", 1, null, null], ["designed", 2, 3, null],
    ]);
    expect(stack.map(railLabel)).toEqual([
      "Page 1", "Page 2, continues page 1 (automatic, read-only)", "Layout page 2, not printed (nothing to print)", "Page 3",
    ]);
    expect(stack.map(gapLine)).toEqual([null, "Page 2 · continues page 1 (automatic)", "Not printed: nothing to print on this page", null]);
    expect(stack[1]?.html).toBe("<p>2</p>");
  });

  test("before the first preview the layout pages are numbered 1, 2, 3 with no continuations", () => {
    const { layout } = threePages();
    expect(stackPages(null, layout).map((p) => p.number)).toEqual([1, 2, 3]);
    expect(stackPages(null, null)).toEqual([]);
  });
});

describe("the status line agrees with what is shown", () => {
  const base = threePages().preview;
  const preview = (extra: Partial<ComposedPreview>): ComposedPreview => ({ ...base, ...extra });

  test("one page and nothing else says nothing", () => {
    expect(statusLine(preview({ sheetPageCount: 1, cardPageCount: 0, blocks: [] }), [])).toBeNull();
  });

  test("counts sheet pages, and card pages apart from them", () => {
    expect(printsText(preview({ sheetPageCount: 3, cardPageCount: 0 }))).toBe("Prints 3 pages");
    expect(printsText(preview({ sheetPageCount: 3, cardPageCount: 7 }))).toBe("Prints 3 pages + 7 card pages");
    expect(printsText(preview({ sheetPageCount: 1, cardPageCount: 1 }))).toBe("Prints 1 page + 1 card page");
    expect(printsText(preview({ sheetPageCount: 1, cardPageCount: 8 }))).toBe("Prints 1 page + 8 card pages");
  });

  test("names the pages blocks continue on, and what is not on the sheet", () => {
    const over = [
      { ...report("p1", "a", 1), overflow: 3, continuesOn: 2 },
      { ...report("p1", "b", 1), overflow: 1, continuesOn: 2 },
      { ...report("p3", "c", 3), printedWholeOn: 4 },
    ];
    expect(continuesText(preview({ blocks: over }))).toBe("3 blocks continue on pages 2 and 4");
    expect(continuesText(preview({ blocks: over.slice(0, 1) }))).toBe("1 block continues on page 2");
    expect(statusLine(preview({ sheetPageCount: 3, cardPageCount: 0, blocks: over.slice(0, 2) }), ["Equipment"]))
      .toBe("Prints 3 pages · 2 blocks continue on page 2 · Not on the sheet: Equipment");
    expect(statusLine(null, ["Vitals", "Skills"])).toBe("Not on the sheet: Vitals, Skills");
    expect(pageList([2, 4, 6])).toBe("2, 4 and 6");
  });

  test("a block that goes on in a block of its own page is not news", () => {
    // Compact: the species traits go on in the next column of page 1.
    const same = [{ ...report("p1", "traits", 1), overflow: 2, continuesOn: 1 }];
    expect(continuesText(preview({ blocks: same }))).toBeNull();
    expect(statusLine(preview({ sheetPageCount: 1, cardPageCount: 8, blocks: same }), [])).toBe("Prints 1 page + 8 card pages");
    expect(continuesOn(same[0])).toBeNull();
  });

  test("a block's ↪ chip names the page it continues on", () => {
    expect(continuesOn(undefined)).toBeNull();
    expect(continuesOn(report("p1", "a", 1))).toBeNull();
    expect(continuesOn({ ...report("p1", "a", 1), overflow: 2, continuesOn: 3 })).toBe(3);
    expect(continuesOn({ ...report("p1", "a", 1), printedWholeOn: 5 })).toBe(5);
  });
});

describe("Add block list", () => {
  const name = (k: string) => CAT.kinds.find((x) => x.id === k)?.name ?? k;

  test("missing core content first, then the groups; placed kinds stay, marked on the sheet", () => {
    const layout = makeLayout();
    const groups = addGroups(CAT, layout, [], name);
    expect(groups.map((g) => g.title)).toEqual(["Not on the sheet", "Core", "Combat & features", "Story"]);
    expect(groups[0]?.options.map((o) => o.name)).toEqual(["Skills"]);
    const abilities = flatOptions(groups).find((o) => o.kind === "abilities");
    expect(abilities).toMatchObject({ type: "kind", onSheet: true });
    expect(kindMark(layout, CAT.kinds.find((k) => k.id === "features")!)).toBeNull();
    // Missing kinds are not listed twice.
    expect(flatOptions(groups).filter((o) => o.kind === "skills")).toHaveLength(1);
  });

  test("a features block for each group is listed after the features block (#142)", () => {
    const combat = addGroups(CAT, makeLayout(), [], name).find((g) => g.title === "Combat & features");
    expect(combat?.options.map((o) => o.name)).toEqual([
      "Vitals", "Weapons & damage cantrips", "Features & traits", "Class features", "Species traits", "Feats", "Background & other",
    ]);
    expect(flatOptions(addGroups(CAT, makeLayout(), [], name, "species")).map((o) => o.kind)).toEqual(["features:species"]);
  });

  test("blocks an import could not place come first; the search filters by name", () => {
    const unplaced: UnplacedBlockInfo[] = [{ page: 1, block: blk("x", "notes", 0, 0, 30, 2) }];
    const groups = addGroups(CAT, makeLayout(), unplaced, name);
    expect(groups[0]).toMatchObject({ title: "From the imported file", options: [{ type: "unplaced", index: 0, name: "Notes (page 2)" }] });
    expect(flatOptions(addGroups(CAT, makeLayout(), unplaced, name, "feat")).map((o) => o.name)).toEqual(["Features & traits", "Class features", "Feats"]);
    expect(addGroups(CAT, makeLayout(), [], name, "zzz")).toEqual([]);
  });
});

describe("the block's bar", () => {
  test("the arrangement list puts the better fit first, marked, and checks the current one", () => {
    const layout = makeLayout();
    const picked: string[] = [];
    const entries = items(arrangementEntries(layout, blk("s", "skills", 0, 40, 9, 6), CAT, (a) => picked.push(a.id)));
    expect(entries.map((e) => [e.label, e.checked])).toEqual([["3 columns (fits better)", false], ["List", true]]);
    entries[0]?.onSelect?.();
    entries[1]?.onSelect?.();
    expect(picked).toEqual(["cols3"]);
  });
});

describe("the ⋯ menu", () => {
  const calls: string[] = [];
  const actions: LayoutMenuActions = {
    saveAs: () => calls.push("saveAs"), layoutSettings: () => calls.push("layout"), addPage: () => calls.push("add"),
    duplicatePage: () => calls.push("dup"), movePage: (d) => calls.push(`move ${d}`), removePage: () => calls.push("remove"),
    pageSettings: () => calls.push("page"), importFile: () => calls.push("import"), exportFile: () => calls.push("export"),
    paper: (p) => calls.push(`paper ${p}`), zoom: (z) => calls.push(`zoom ${z}`), ink: (on) => calls.push(`ink ${on}`),
    shortcuts: () => calls.push("keys"), discard: () => calls.push("discard"),
  };
  const state = { page: 0, pageCount: 1, paper: "letter" as const, zoom: "fit" as const, ink: false, classic: false, dirty: false, mac: true };

  test("holds every file, page and view action, with no separate Use for all characters", () => {
    const labels = items(layoutMenuEntries(state, actions)).map((e) => e.label);
    expect(labels).toEqual([
      "Save as...", "Layout settings...", "Add a page", "Duplicate this page", "Move this page earlier", "Move this page later",
      "Remove this page", "Page settings...", "Import...", "Export...", "Paper: Letter", "Zoom: Fit page", "Ink-saving look",
      "Keyboard shortcuts", "Discard changes",
    ]);
  });

  test("disables what cannot be done, and the submenus pick paper and zoom", () => {
    const all = items(layoutMenuEntries(state, actions));
    const by = (l: string) => all.find((e) => e.label === l)!;
    expect(["Move this page earlier", "Move this page later", "Remove this page", "Discard changes"].map((l) => by(l).disabled)).toEqual([true, true, true, true]);
    const paper = items(by("Paper: Letter").submenu!);
    expect(paper.map((e) => [e.label, e.role, e.checked])).toEqual([["Letter", "menuitemradio", true], ["A4", "menuitemradio", false]]);
    paper[1]?.onSelect?.();
    items(by("Zoom: Fit page").submenu!).find((e) => e.label === "125%")?.onSelect?.();
    by("Ink-saving look").onSelect?.();
    expect(calls).toEqual(["paper a4", "zoom 1.25", "ink true"]);
    const classic = items(layoutMenuEntries({ ...state, classic: true }, actions)).find((e) => e.id === "ink")!;
    expect([classic.checked, classic.disabled]).toEqual([true, true]);
  });

  test("the rail's page items act on that page", () => {
    const p = items(pageEntries({ page: 2, pageCount: 3 }, actions));
    expect(p.map((e) => !!e.disabled)).toEqual([false, false, false, true, false, false]);
  });

  test("the shortcuts list names the platform's keys", () => {
    expect(shortcutRows(true).map(([k]) => k)).toContain("⌘ + Z");
    expect(shortcutRows(false).map(([k]) => k)).toContain("Ctrl + Shift + Z");
  });
});

describe("Done on a built-in", () => {
  test('names the copy "<name> (edited)", counting on when that name is taken', () => {
    expect(editedName("Classic", [])).toBe("Classic (edited)");
    expect(editedName("Classic", ["Classic (edited)", "Classic (edited 2)"])).toBe("Classic (edited 3)");
  });
});

describe("leaving with unsaved changes", () => {
  test("only in-app links to other pages are held", () => {
    expect(linkRoute("#/build")).toBe("/build");
    expect(linkRoute("/builder")).toBe("/builder");
    expect(linkRoute("https://example.org")).toBeNull();
    expect(linkRoute("//example.org")).toBeNull();
    expect(linkRoute(null)).toBeNull();
    expect(leavesSheet("/build")).toBe(true);
    expect(leavesSheet("/sheet")).toBe(false);
    expect(leavesSheet("/sheet?preview=1")).toBe(false);
  });
});

describe("zoom", () => {
  test("Fit page shows one whole page, rounded down; steps and pinch stay in range", () => {
    const letter = { width: 612, height: 792 };
    expect(fitScale(0, 0, letter)).toBe(1);
    const s = fitScale(800, 750, letter);
    expect(s * 792 * (4 / 3)).toBeLessThanOrEqual(750 - 24);
    expect(stepZoom(0.71, 1)).toBe(0.75);
    expect(stepZoom(0.75, -1)).toBe(0.5);
    expect(stepZoom(2, 1)).toBe(2);
    expect(pinchZoom(1, -10000)).toBe(2.5);
    expect(zoomLabel("fit")).toBe("Fit page");
    expect(zoomLabel(1.25)).toBe("125%");
    expect([zoomKey({ key: "=", metaKey: true }), zoomKey({ key: "-", ctrlKey: true }), zoomKey({ key: "0", ctrlKey: true }), zoomKey({ key: "=" })])
      .toEqual(["in", "out", "fit", null]);
  });
});
