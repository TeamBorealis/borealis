import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { expectEqual } from '../../support/index.js';
import { type EditorCtx as Ctx, focusBlock, live, menu, openEditor, removeBlock } from '../../support/sheet-editor.js';

// #87 layout editor file actions and look (§10, §11 redesign, §20) on the web mock. Done saves: a built-in becomes
// "<name> (edited)" with no name prompt, is put in use for every character, and the editor goes back to the preview.
// Save as, Export, Import and Discard changes are in the ⋯ menu; a layout file dropped on the editor imports (Replace /
// Keep both). Leaving by a tab with unsaved changes asks. The web mock's engine estimates fit from comfortable sizes
// (ui/src/api/mock/sheet-engine-mock.ts).

const picker = (ctx: Ctx) => ctx.screen.getByRole('complementary', 'Layout editor').getByRole('button', /Layout \(all characters\)/);

describe('#87 layout editor file actions (web mock)', { tags: ['sheet-layouts'] }, () => {
  test('Done saves a built-in as "<name> (edited)", puts it in use and goes back to the preview', async (ctx) => {
    await openEditor(ctx);
    await removeBlock(ctx, 'Equipment');
    await expect(picker(ctx)).toHaveAccessibleName(/\(unsaved changes\)/);
    await ctx.screen.getByRole('button', 'Done').tap();
    await expect(ctx.screen.getByRole('complementary', 'Layout editor')).toBeHidden();
    await expect(ctx.screen.getByRole('button', 'Edit layout')).toBeVisible();
    await expect(ctx.screen.getByRole('group', 'Layout and design').getByRole('button', /Layout \(all characters\)/)).toHaveText(/Borealis \(edited\)/);
    await expect(ctx.screen.getByText('Saved "Borealis (edited)". Every character\'s sheet uses it.')).toBeVisible();
  });

  test('asks about unsaved changes before leaving by a tab', async (ctx) => {
    await openEditor(ctx);
    await removeBlock(ctx, 'Equipment');
    await ctx.screen.getByRole('navigation', 'Main').getByRole('link', 'Build').tap();
    const ask = ctx.screen.getByRole('dialog', 'Unsaved changes');
    await expect(ask).toBeVisible();
    await ask.getByRole('button', 'Discard changes').tap();
    await expect(ctx.screen.getByRole('complementary', 'Layout editor')).toBeHidden();
    const hash = await ctx.browser.evaluate((_: null) => location.hash, null);
    expectEqual('the tab was followed', '#/builder', hash);
  });

  test('exports a layout and imports the file again by dropping it on the editor (Keep both)', async (ctx) => {
    await openEditor(ctx);
    await removeBlock(ctx, 'Equipment');
    await menu(ctx, 'Save as...');
    await ctx.screen.getByRole('dialog', 'Save layout as').getByRole('button', 'Save').tap();
    await expect(picker(ctx)).toHaveText(/Borealis \(edited\)/);
    // Keep the exported bytes instead of downloading them.
    await ctx.browser.evaluate((_: null) => {
      const w = window as unknown as { __leExport?: Blob };
      const orig = URL.createObjectURL.bind(URL);
      URL.createObjectURL = (b: Blob | MediaSource) => { if (b instanceof Blob) w.__leExport = b; return orig(b); };
      return true;
    }, null);
    await menu(ctx, 'Export...');
    await expect(live(ctx)).toHaveText('Exported Borealis (edited).sheet-layout.json.');
    await ctx.browser.evaluate(async (_: null) => {
      const blob = (window as unknown as { __leExport: Blob }).__leExport;
      const file = new File([await blob.text()], 'Borealis (edited).sheet-layout.json', { type: 'application/json' });
      const dt = new DataTransfer();
      dt.items.add(file);
      document.querySelector('.le-root')!.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: dt }));
      return true;
    }, null);
    const conflict = ctx.screen.getByRole('dialog', 'Layout already here');
    await expect(conflict).toBeVisible();
    await conflict.getByRole('button', 'Keep both').tap();
    await expect(live(ctx)).toHaveText(/^Imported Borealis \(edited\)/);
    // The imported copy has the same blocks: Equipment is still off page 1.
    await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 6/)).toBeVisible();
    await expect(ctx.screen.getByRole('group', /^Equipment, column 9, row 53/)).toBeHidden();
  });

  test('Export writes what the editor shows, unsaved changes included; Discard changes goes back', async (ctx) => {
    await openEditor(ctx);
    await ctx.browser.evaluate((_: null) => {
      const w = window as unknown as { __leExports: Blob[] };
      w.__leExports = [];
      const orig = URL.createObjectURL.bind(URL);
      URL.createObjectURL = (b: Blob | MediaSource) => { if (b instanceof Blob) w.__leExports.push(b); return orig(b); };
      return true;
    }, null);
    const equipmentIn = (i: number) => ctx.browser.evaluate(async (n: number) => {
      const blob = (window as unknown as { __leExports: Blob[] }).__leExports[n]!;
      const layout = JSON.parse(await blob.text()) as { name: string; pages: { blocks: { kind: string }[] }[] };
      return `${layout.name}: ${layout.pages.flatMap((p) => p.blocks).filter((b) => b.kind === 'equipment').length}`;
    }, i);
    await menu(ctx, 'Export...');
    await expect(live(ctx)).toHaveText(/^Exported Borealis\.sheet-layout\.json\.$/);
    const before = await equipmentIn(0);
    await removeBlock(ctx, 'Equipment');
    await menu(ctx, 'Export...');
    await expect(live(ctx)).toHaveText('Exported Borealis (edited).sheet-layout.json.');
    const after = await equipmentIn(1);
    const n = Number(before.split(': ')[1]);
    expectEqual('the unsaved removal is in the file', `Borealis (edited): ${n - 1}`, after);
    // Still unsaved: exporting does not save.
    await expect(picker(ctx)).toHaveAccessibleName(/\(unsaved changes\)/);
    await menu(ctx, 'Discard changes');
    await expect(live(ctx)).toHaveText('Changes discarded. Ctrl+Z to undo.');
    await expect(ctx.screen.getByRole('group', /^Equipment, column 9, row 53/)).toBeVisible();
  });

  test('the design picker in the left column changes the design and says so', async (ctx) => {
    await openEditor(ctx);
    const column = ctx.screen.getByRole('complementary', 'Layout editor');
    await column.getByRole('button', /Design \(this character\)/).tap();
    await ctx.screen.getByRole('menu', 'Design (this character)').getByRole('menuitemradio', /^Wizard/).first().tap();
    await expect(column.getByRole('button', /Design \(this character\)/)).toHaveText(/Wizard/);
    await expect(live(ctx)).toHaveText('Design: Wizard.');
  });

  test('a block that continues shows a ↪ chip with the page, and the status line says so', async (ctx) => {
    await openEditor(ctx);
    await expect(ctx.browser.locator('.le-status')).toHaveText(/Prints \d+ /);
    // Shrink the spell list to the 2 x 2 floor so its entries must continue.
    await focusBlock(ctx, 'Spell list');
    for (let i = 0; i < 52; i++) await ctx.browser.keyboard.press('Shift+ArrowUp');
    for (let i = 0; i < 10; i++) await ctx.browser.keyboard.press('Shift+ArrowLeft');
    await expect(ctx.browser.locator('.le-chip-cont')).toHaveText(/^\d+$/);
    // The chip sits just off the paper: it covers no block and none of the design's border art (run 5: it sat on the frame).
    const covered = await ctx.browser.evaluate((_: null) => {
      const el = document.querySelector<HTMLElement>('.le-chip-cont')!;
      const chip = el.getBoundingClientRect();
      const page = el.closest('.le-stage')!.querySelector<HTMLElement>('.le-page')!;
      const paper = page.getBoundingClientRect();
      const out = [...page.querySelectorAll<HTMLElement>('.le-blk')]
        .filter((b) => { const r = b.getBoundingClientRect(); return chip.left < r.right && r.left < chip.right && chip.top < r.bottom && r.top < chip.bottom; })
        .map((b) => b.getAttribute('aria-label') ?? '');
      if (chip.left < paper.right && paper.left < chip.right) out.push(`on the paper (${Math.round(chip.left)}..${Math.round(chip.right)} vs ${Math.round(paper.left)}..${Math.round(paper.right)})`);
      return out.join('; ');
    }, null);
    expectEqual('the chip is off the paper and covers no block', '', covered);
    await expect(ctx.browser.locator('.le-status')).toHaveText(/continues? on pages? \d+/);
    await expect(ctx.screen.getByRole('navigation', 'Pages').getByRole('button', /continues page \d+ \(automatic, read-only\)/)).toBeVisible();
  });
});
