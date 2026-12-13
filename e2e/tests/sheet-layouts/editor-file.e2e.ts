import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { bootToHome, expectEqual } from '../../support/index.js';
import { openCharacterTile } from '../../support/flows-b.js';

// #87 layout editor file actions and look (§10, §11.1, §20) on the web mock: Save on a built-in asks for a name and saves
// "<name> (edited)" to My layouts; Set as default puts it in use; Export then Import (dropped on the editor) round-trips
// with Replace / Keep both; the design picker in the toolbar changes the status bar; a block shrunk to the floor shows
// the overflow badge (the web mock's engine estimates fit from comfortable sizes: ui/src/api/mock/sheet-engine-mock.ts).

type Ctx = Parameters<typeof bootToHome>[0] & Parameters<typeof openCharacterTile>[0];

async function openEditor(ctx: Ctx): Promise<void> {
  await bootToHome(ctx, '/?sheetLayouts=1#/characters');
  await openCharacterTile(ctx, 'Brannoc Ironvale');
  await ctx.browser.evaluate((_: null) => { location.hash = '#/sheet'; return true; }, null);
  await ctx.screen.getByRole('button', 'Edit layout').tap();
  await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 6/)).toBeVisible();
}

async function removeBlock(ctx: Ctx, label: string): Promise<void> {
  await ctx.browser.evaluate((l: string) => {
    [...document.querySelectorAll<HTMLElement>('.le-blk')].find((b) => (b.getAttribute('aria-label') ?? '').startsWith(l))?.focus();
    return true;
  }, label);
  await ctx.browser.keyboard.press('Delete');
}

const toolbar = (ctx: Ctx) => ctx.screen.getByRole('toolbar', 'Layout editor');

describe('#87 layout editor file actions (web mock)', { tags: ['sheet-layouts'] }, () => {
  test('saves a built-in as "<name> (edited)" and sets it as the default', async (ctx) => {
    await openEditor(ctx);
    await removeBlock(ctx, 'Equipment');
    await expect(toolbar(ctx).getByRole('button', /Layout/)).toHaveText(/\*/);
    await toolbar(ctx).getByRole('button', 'Save').tap();
    const dialog = ctx.screen.getByRole('dialog', 'Save layout as');
    await expect(dialog.getByRole('textbox')).toHaveValue('Borealis (edited)');
    await dialog.getByRole('button', 'Save').tap();
    await expect(ctx.screen.getByTestId('le-live')).toHaveText('Saved as "Borealis (edited)" in My layouts.');
    await expect(toolbar(ctx).getByRole('button', /Layout/)).toHaveText(/Borealis \(edited\)/);
    await toolbar(ctx).getByRole('button', 'Set as default').tap();
    await expect(ctx.screen.getByTestId('le-live')).toHaveText('Every character\'s sheet now uses "Borealis (edited)".');
    await expect(toolbar(ctx).getByRole('button', 'Default layout')).toBeDisabled();
  });

  test('asks about unsaved changes before closing', async (ctx) => {
    await openEditor(ctx);
    await removeBlock(ctx, 'Equipment');
    await toolbar(ctx).getByRole('button', 'Close').tap();
    const ask = ctx.screen.getByRole('dialog', 'Unsaved changes');
    await expect(ask).toBeVisible();
    await ask.getByRole('button', 'Discard changes').tap();
    await expect(toolbar(ctx)).toBeHidden();
    await expect(ctx.screen.getByRole('button', 'Edit layout')).toBeVisible();
  });

  test('exports a layout and imports the file again by dropping it on the editor (Keep both)', async (ctx) => {
    await openEditor(ctx);
    await removeBlock(ctx, 'Equipment');
    await toolbar(ctx).getByRole('button', 'Save').tap();
    await ctx.screen.getByRole('dialog', 'Save layout as').getByRole('button', 'Save').tap();
    await expect(toolbar(ctx).getByRole('button', /Layout/)).toHaveText(/Borealis \(edited\)/);
    // Keep the exported bytes instead of downloading them.
    await ctx.browser.evaluate((_: null) => {
      const w = window as unknown as { __leExport?: Blob };
      const orig = URL.createObjectURL.bind(URL);
      URL.createObjectURL = (b: Blob | MediaSource) => { if (b instanceof Blob) w.__leExport = b; return orig(b); };
      return true;
    }, null);
    await toolbar(ctx).getByRole('button', 'Export').tap();
    await expect(ctx.screen.getByTestId('le-live')).toHaveText('Exported Borealis (edited).sheet-layout.json.');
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
    await expect(ctx.screen.getByTestId('le-live')).toHaveText(/^Imported Borealis \(edited\)/);
    // The imported copy has the same blocks: Equipment is still off page 1.
    await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 6/)).toBeVisible();
    await expect(ctx.screen.getByRole('group', /^Equipment,/)).toBeHidden();
  });

  test('Export writes what the editor shows, unsaved changes included', async (ctx) => {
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
    await toolbar(ctx).getByRole('button', 'Export').tap();
    await expect(ctx.screen.getByTestId('le-live')).toHaveText(/^Exported Borealis\.sheet-layout\.json\.$/);
    const before = await equipmentIn(0);
    await removeBlock(ctx, 'Equipment');
    await toolbar(ctx).getByRole('button', 'Export').tap();
    await expect(ctx.screen.getByTestId('le-live')).toHaveText('Exported Borealis (edited).sheet-layout.json.');
    const after = await equipmentIn(1);
    const n = Number(before.split(': ')[1]);
    expectEqual('the unsaved removal is in the file', `Borealis (edited): ${n - 1}`, after);
    // Still unsaved: exporting does not save.
    await expect(toolbar(ctx).getByRole('button', /Layout/)).toHaveText(/\*/);
  });

  test('the design picker changes the design shown in the status bar', async (ctx) => {
    await openEditor(ctx);
    const status = ctx.browser.locator('.le-status');
    await expect(status).toHaveText(/Design: /);
    await toolbar(ctx).getByRole('button', /Design/).tap();
    await ctx.screen.getByRole('menu', 'Design').getByRole('menuitemradio', /^Wizard/).first().tap();
    await expect(status).toHaveText(/Design: Wizard/);
    await expect(ctx.screen.getByTestId('le-live')).toHaveText('Design: Wizard.');
  });

  test('shows an overflow badge where a block continues', async (ctx) => {
    await openEditor(ctx);
    await expect(ctx.browser.locator('.le-status')).toHaveText(/Prints \d+ pages?/);
    // Shrink the spell list to the 2 x 2 floor so its entries must continue.
    await ctx.screen.getByRole('button', /^Page 3, /).tap();
    await ctx.browser.evaluate((_: null) => {
      [...document.querySelectorAll<HTMLElement>('.le-blk')].find((b) => (b.getAttribute('aria-label') ?? '').startsWith('Spell list'))?.focus();
      return true;
    }, null);
    for (let i = 0; i < 52; i++) await ctx.browser.keyboard.press('Shift+ArrowUp');
    for (let i = 0; i < 10; i++) await ctx.browser.keyboard.press('Shift+ArrowLeft');
    const badge = await ctx.browser.evaluate((_: null) => document.querySelector('.le-badge.warn, .le-badge.bad')?.textContent ?? '', null);
    expectEqual('an overflow badge is shown', 'yes', /^(\+\d+ → p\.\d+|⤵ printed in full on page \d+)$/.test(badge) ? 'yes' : badge);
  });
});
