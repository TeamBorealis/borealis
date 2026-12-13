import { describe, expect, it } from "vitest";
import type { SheetLayout } from "../types/sheetLayout";
import { MockApi } from "./MockApi";
import { MOCK_BLOCK_KINDS } from "./sheet-catalogue";
import { listMockDesigns, resolveMockDesign } from "./sheet-designs";
import { cellRect, mockAdaptSwap, mockComposePreview, mockNearestNeighbour } from "./sheet-engine-mock";
import { builtinLayout, classicTransition, defaultTransition, leavesOut, parseLayout } from "./sheet-layouts";

const b64 = (s: string) => btoa(unescape(encodeURIComponent(s)));
const api = () => new MockApi({ sheetLayouts: true });
const firstId = async (a: MockApi) => (await a.listCharacters())[0]!.id;

describe("mock sheet layouts (#87)", () => {
  it("lists the built-ins in picker order with Borealis as one edition pair, and the hidden switch", async () => {
    const a = api();
    const list = await a.listLayouts();
    expect(list.layouts.map((l) => l.id)).toEqual(["builtin:borealis", "builtin:compact", "builtin:classic", "builtin:blank"]);
    expect(list.defaultId).toBe("builtin:borealis");
    expect(list.classic).toBe(false);
    expect(list.note).toBeNull();
    expect((await a.getSettings()).features.sheetLayouts).toBe(true);
    expect((await new MockApi().getSettings()).features.sheetLayouts).toBe(false);
  });

  it("only uses catalogue kinds in the built-in layouts", () => {
    const kinds = new Set(MOCK_BLOCK_KINDS.map((k) => k.id));
    for (const id of ["builtin:borealis", "builtin:compact", "builtin:classic", "builtin:blank"]) {
      const l = builtinLayout(id)!;
      expect(l.pages.flatMap((p) => p.blocks).every((b) => kinds.has(b.kind))).toBe(true);
    }
    expect(builtinLayout("builtin:borealis", "2014")!.id).toBe("builtin:borealis-2014");
  });

  it("saves a built-in as a copy named '(edited)' that keeps the Classic style", async () => {
    const a = api();
    const classic = await a.readLayout({ layoutId: "builtin:classic" });
    const saved = await a.saveLayout({ layout: classic });
    expect(saved.copied).toBe(true);
    expect(saved.layout.id).not.toBe("builtin:classic");
    expect(saved.layout.name).toBe("Classic (edited)");
    expect(saved.layout.style).toBe("classic");
    expect(saved.list.layouts.some((l) => l.id === saved.layout.id && !l.builtin)).toBe(true);
    // A user layout saves in place.
    const again = await a.saveLayout({ layout: { ...saved.layout, name: "Mine" } });
    expect(again.copied).toBe(false);
    expect(again.layout.id).toBe(saved.layout.id);
  });

  it("refuses to save overlapping blocks", async () => {
    const a = api();
    const l = await a.readLayout({ layoutId: "builtin:compact" });
    const p0 = l.pages[0]!;
    const bad: SheetLayout = { ...l, pages: [{ ...p0, blocks: [...p0.blocks, { ...p0.blocks[0]!, id: "dup-x" }] }, ...l.pages.slice(1)] };
    await expect(a.saveLayout({ layout: bad })).rejects.toMatchObject({ code: "invalid_argument" });
  });

  it("asks Replace or Keep both on an id conflict, and takes offending blocks off", async () => {
    const a = api();
    const saved = (await a.saveLayout({ layout: await a.readLayout({ layoutId: "builtin:blank" }), saveAs: true })).layout;
    const bytes = b64(JSON.stringify(saved));
    const first = await a.importLayout({ bytesBase64: bytes });
    expect(first.status).toBe("conflict");
    expect(first.existingName).toBe(saved.name);
    const both = await a.importLayout({ bytesBase64: bytes, onConflict: "keepBoth" });
    expect(both.status).toBe("imported");
    expect(both.layout.id).not.toBe(saved.id);
    expect(both.layout.name).toBe(`${saved.name} (2)`);
    const replace = await a.importLayout({ bytesBase64: bytes, onConflict: "replace" });
    expect(replace.layout.id).toBe(saved.id);
    const out: SheetLayout = { ...saved, id: "x-1", pages: [{ ...saved.pages[0]!, blocks: [...saved.pages[0]!.blocks, { id: "far", kind: "notes", x: 11, y: 57, w: 2, h: 2 }] }] };
    const r = await a.importLayout({ bytesBase64: b64(JSON.stringify(out)) });
    expect(r.unplaced.map((u) => u.block.id)).toEqual(["far"]);
    expect(r.layout.pages[0]!.blocks.some((b) => b.id === "far")).toBe(false);
    expect(r.problems[0]!.message).toMatch(/outside the grid/);
  });

  it("refuses files that are not layouts or come from a newer Borealis", () => {
    expect(() => parseLayout(b64("nope"))).toThrow(/not valid JSON/);
    expect(() => parseLayout(b64(JSON.stringify({ format: "x" })))).toThrow(/not a Borealis sheet layout/);
    expect(() => parseLayout(b64(JSON.stringify({ format: "borealis.sheet-layout", version: 2 })))).toThrow(/newer Borealis/);
  });

  it("exports <name>.sheet-layout.json", async () => {
    const r = await api().exportLayout({ layoutId: "builtin:compact" });
    expect(r.fileName).toBe("Compact (one page).sheet-layout.json");
    expect(JSON.parse(decodeURIComponent(escape(atob(r.dataBase64!)))).id).toBe("builtin:compact");
  });

  it("switches Classic on and off, remembering the default, and keeps it in step with the list", async () => {
    const a = api();
    const compact = await a.setDefaultLayout({ layoutId: "builtin:compact" });
    expect(compact.classic).toBe(false);
    const on = await a.setClassic({ on: true });
    expect(on.defaultId).toBe("builtin:classic");
    expect(on.classic).toBe(true);
    expect((await a.getSettings()).sheet.classicReturn).toBe("builtin:compact");
    const off = await a.setClassic({ on: false });
    expect(off.defaultId).toBe("builtin:compact");
    expect((await a.getSettings()).sheet.classicReturn).toBeNull();
    // An edited Classic is what the switch uses from then on.
    const edited = (await a.saveLayout({ layout: await a.readLayout({ layoutId: "builtin:classic" }) })).layout;
    expect((await a.setClassic({ on: true })).defaultId).toBe(edited.id);
    // Picking a non-Classic layout turns the switch off.
    expect((await a.setDefaultLayout({ layoutId: "builtin:blank" })).classic).toBe(false);
  });

  it("pure Classic transitions", () => {
    const isC = (id: string) => id.includes("classic");
    expect(classicTransition({ layout: "u1", classicReturn: null }, true, isC, null, () => true)).toEqual({ layout: "builtin:classic", classicReturn: "u1" });
    expect(classicTransition({ layout: "builtin:classic", classicReturn: "gone" }, false, isC, null, () => false)).toEqual({ layout: "builtin:borealis", classicReturn: null });
    expect(defaultTransition({ layout: "u1", classicReturn: null }, "my-classic", isC)).toEqual({ layout: "my-classic", classicReturn: "u1" });
    expect(defaultTransition({ layout: "my-classic", classicReturn: "u1" }, "u2", isC)).toEqual({ layout: "u2", classicReturn: null });
  });

  it("falls back to Borealis with a note when the default layout is missing, and lists what a layout leaves out", async () => {
    const a = api();
    a.presetSettings({ sheet: { ...(await a.getSettings()).sheet, layout: "gone" } });
    const list = await a.listLayouts();
    expect(list.effectiveId).toBe("builtin:borealis");
    expect(list.note).toMatch(/not on this device/);
    expect(leavesOut(builtinLayout("builtin:blank"))).toContain("Spell list");
    // The Borealis layouts print the slots in their full spell table; a list by level shows none.
    for (const id of ["builtin:borealis-2014", "builtin:borealis-2024", "builtin:compact", "builtin:classic"]) expect(leavesOut(builtinLayout(id))).toEqual([]);
    const byLevel = builtinLayout("builtin:borealis-2024")!;
    byLevel.pages.forEach((p) => p.blocks.forEach((b) => { if (b.kind === "spells") b.arrangement = "by-level"; }));
    expect(leavesOut(byLevel)).toEqual(["Spellcasting & slots"]);
  });

  it("resolves Auto by the highest class with the Rust wording, and orders the designs", () => {
    const cls = (name: string, level: number, isMain: boolean, sub?: string) => ({ slotId: name, classId: null, name, level, hitDie: 8, isMain, subclass: sub ? { id: sub, name: sub, type: "Archetype" as never, source: "" } : null, hpRolls: [], hpAverage: [], multiclassPrerequisite: null, prerequisitesUnmet: false });
    const r = resolveMockDesign("auto", [cls("Fighter", 2, true), cls("Wizard", 7, false, "Evoker")]);
    expect(r.design.id).toBe("expansion.wizard.evoker");
    expect(r.reason).toBe("Wizard · Evoker expansion: Wizard 7 is the highest class (Fighter 2), and its subclass Evoker has an expansion");
    expect(resolveMockDesign("borealis", []).design.id).toBe("general");
    expect(resolveMockDesign("class.nope", []).fellBack).toBe(true);
    const ds = listMockDesigns();
    expect(ds[0]!.kind).toBe("general");
    const wiz = ds.findIndex((d) => d.id === "class.wizard");
    expect(ds[wiz + 1]!.id).toBe("expansion.wizard.evoker");
  });

  it("new characters start on Auto only while the switch is on; seeded ones keep Borealis", async () => {
    const on = api();
    const seeded = await on.getSnapshot({ characterId: await firstId(on) });
    expect(seeded.details.sheetDesign).toBe("borealis");
    const req = { name: "N", ruleset: "dnd2024" as const, startingLevel: 1, gender: "", abilityMethod: "manual" as const, options: {} };
    expect((await on.createCharacter({ request: req })).details.sheetDesign).toBe("auto");
    expect((await new MockApi().createCharacter({ request: req })).details.sheetDesign).toBe("borealis");
  });

  it("stores the design and art amount on the character", async () => {
    const a = api();
    const id = await firstId(a);
    expect((await a.setCharacterDesign({ characterId: id, design: "class.wizard" })).details.sheetDesign).toBe("class.wizard");
    await expect(a.setCharacterDesign({ characterId: id, design: "nope" })).rejects.toMatchObject({ code: "invalid_argument" });
    expect((await a.setCharacterArt({ characterId: id, amount: 80 })).details.sheetArt).toBe(80);
    await expect(a.setCharacterArt({ characterId: id, amount: 101 })).rejects.toMatchObject({ code: "invalid_argument" });
    const info = await a.designInfo({ characterId: id });
    expect(info.artAmount).toBe(80);
    expect(info.artFollowsDefault).toBe(false);
    expect(info.design.id).toBe("class.wizard");
  });

  it("mock compose preview: engine shapes, rectangles from the grid, overflow only in a crowded block", () => {
    const l = builtinLayout("builtin:borealis", "2014")!;
    expect(cellRect("letter", { x: 0, y: 0, w: 12, h: 58 })).toEqual({ x: 42, y: 40, w: 528, h: 690 });
    const info = { choice: "auto", design: { id: "general", name: "Borealis", label: "Borealis", accent: "#B38000", kind: "general" as const }, reason: "r", fellBack: false, artAmount: 45, artFollowsDefault: true, inkUse: { tier: "low" as const, percent: 2, pdfKb: 70 } };
    const p = mockComposePreview(l, "letter", info, []);
    expect(p.pages.map((x) => x.kind)).toEqual(l.pages.map((_, i) => ({ type: "designed", index: i })));
    expect(p.blocks).toHaveLength(l.pages.flatMap((x) => x.blocks).length);
    expect(p.blocks.every((r) => r.overflow === 0 && r.printedWholeOn === null)).toBe(true);
    expect(p.blocks[0]!.pageId).toBe(l.pages[0]!.id);
    expect(p.design.fellBack).toBe(false);
    const spells = l.pages[2]!;
    const crowded = { ...l, pages: l.pages.map((pg, i) => (i !== 2 ? pg : { ...spells, blocks: spells.blocks.map((b) => (b.kind === "spells" ? { ...b, h: 2, w: 2 } : b)) })) };
    const q = mockComposePreview(crowded, "letter", info, []);
    const r = q.blocks.find((b) => b.blockId === "p3-spells")!;
    expect(r.overflow).toBeGreaterThan(0);
    expect(r.continuesOn).toBe(4);
    expect(q.pages[3]).toMatchObject({ kind: { type: "continuation", index: 2 }, number: 4 });
  });

  it("mock swap: an exact exchange, each block adapting by comfortable size; the engine's neighbour rule", () => {
    const l = builtinLayout("builtin:borealis", "2014")!;
    const s = mockAdaptSwap(l, 0, "p1-attacks", "p1-skills");
    const at = (id: string) => s.layout.pages[0]!.blocks.find((b) => b.id === id)!;
    const before = (id: string) => l.pages[0]!.blocks.find((b) => b.id === id)!;
    expect([at("p1-attacks").x, at("p1-attacks").y, at("p1-attacks").w, at("p1-attacks").h]).toEqual([before("p1-skills").x, before("p1-skills").y, before("p1-skills").w, before("p1-skills").h]);
    expect(s.blocks[0]).toMatchObject({ blockId: "p1-attacks", arrangement: "compact", arrangementChanged: true });
    expect(s.blocks[1]).toMatchObject({ blockId: "p1-skills", arrangement: "three-columns" });
    expect(s.toast).toBe(`Swapped ${s.blocks[0].name} (${s.blocks[0].detail}) and ${s.blocks[1].name} (${s.blocks[1].detail}).`);
    expect(s.blocks[0].badge).toMatch(/: → name, hit, damage, fits$/);
    expect(() => mockAdaptSwap(l, 0, "p1-skills", "p1-skills")).toThrow(/Cannot swap/);
    expect(mockNearestNeighbour(l, 0, "p1-skills", "up")).toBe("p1-abilities");
    expect(mockNearestNeighbour(l, 0, "p1-skills", "down")).toBeNull();
  });
});
