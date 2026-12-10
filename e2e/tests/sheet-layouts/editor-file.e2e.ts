import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { bootToHome, expectEqual } from '../../support/index.js';
import { openCharacterTile } from '../../support/flows-b.js';

// #87 layout editor file actions and look (§10, §11.1, §20) on the web mock: Save on a built-in asks for a name and saves
// "<name> (edited)" to My layouts; Set as default puts it in use; Export then Import (dropped on the editor) round-trips
// with Replace / Keep both; the design picker in the toolbar changes the status bar. The overflow badge needs the real
// engine's measurements, so that check runs only when the preview is not provisional (no "Fit measurements" note).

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

  test('the design picker changes the design shown in the status bar', async (ctx) => {
    await openEditor(ctx);
    const status = ctx.browser.locator('.le-status');
    await expect(status).toHaveText(/Design: /);
    await toolbar(ctx).getByRole('button', /Design/).tap();
    await ctx.screen.getByRole('menu', 'Design').getByRole('menuitemradio', /^Wizard/).first().tap();
    await expect(status).toHaveText(/Design: Wizard/);
    await expect(ctx.screen.getByTestId('le-live')).toHaveText('Design: Wizard.');
  });

  test('shows an overflow badge where a block continues (real engine only)', async (ctx) => {
    await openEditor(ctx);
    await expect(ctx.browser.locator('.le-status')).toHaveText(/Prints \d+ pages?/);
    const provisional = await ctx.browser.evaluate((_: null) => /Fit measurements arrive/.test(document.querySelector('.le-status')?.textContent ?? ''), null);
    if (provisional) return; // The provisional preview reports no overflow (§13 stand-in); nothing to check yet.
    // Shrink the spell list to the 2 x 2 floor so its entries must continue.
    await ctx.screen.getByRole('button', /^Page 3, /).tap();
    await ctx.browser.evaluate((_: null) => {
      [...document.querySelectorAll<HTMLElement>('.le-blk')].find((b) => (b.getAttribute('aria-label') ?? '').startsWith('Spell list'))?.focus();
      return true;
    }, null);
    for (let i = 0; i < 46; i++) await ctx.browser.keyboard.press('Shift+ArrowUp');
    const badge = await ctx.browser.evaluate((_: null) => document.querySelector('.le-badge.warn, .le-badge.bad')?.textContent ?? '', null);
    expectEqual('an overflow badge is shown', 'yes', /^(\+\d+ → p\.\d+|⤵ printed in full on page \d+)$/.test(badge) ? 'yes' : badge);
  });
});
