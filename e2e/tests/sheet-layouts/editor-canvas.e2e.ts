import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { bootToHome, expectEqual } from '../../support/index.js';
import { openCharacterTile } from '../../support/flows-b.js';

// #87 layout editor canvas (§11, §20) on the web mock at desktop size, hidden switch `?sheetLayouts=1`. Brannoc is a 2014
// character, so the editor opens the Borealis 2014 layout. The mock's compose preview and swap are the provisional
// stand-ins (frames only; a swap exchanges the two rectangles exactly and keeps both arrangements), so assertions about an
// arrangement switching run only when the preview is not provisional (the status bar then has no "Fit measurements" note).
// The Borealis pages are packed edge to edge, so the move, resize and delete tests build their own page: a new page with a
// Portrait (3 x 8) and a Companion (6 x 16) added from the palette at the first free spots, column 1 and column 4 of row 4.
// Pointer drags are sent as PointerEvents from the page so they do not depend on the runner's mouse API.

type Ctx = Parameters<typeof bootToHome>[0] & Parameters<typeof openCharacterTile>[0];

async function openEditor(ctx: Ctx): Promise<void> {
  await bootToHome(ctx, '/?sheetLayouts=1#/characters');
  await openCharacterTile(ctx, 'Brannoc Ironvale');
  await ctx.browser.evaluate((_: null) => { location.hash = '#/sheet'; return true; }, null);
  await ctx.screen.getByRole('button', 'Edit layout').tap();
  await expect(ctx.screen.getByRole('toolbar', 'Layout editor')).toBeVisible();
  await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 6/)).toBeVisible();
}

/** A new page 6 with a Portrait at column 1, row 4 (3 x 8) and a Companion at column 4, row 4 (6 x 16). */
async function portraitPage(ctx: Ctx): Promise<void> {
  await ctx.screen.getByRole('button', 'Add a page').tap();
  await expect(ctx.screen.getByRole('button', /^Page 6, /)).toBeVisible();
  const palette = ctx.screen.getByRole('navigation', 'Blocks');
  await palette.getByRole('button', /^Add Portrait/).press('Enter');
  await expect(ctx.screen.getByRole('group', /^Portrait, column 1, row 4, 3 by 8 cells/)).toBeVisible();
  await palette.getByRole('button', /^Add Companion/).press('Enter');
  await expect(ctx.screen.getByRole('group', /^Companion, column 4, row 4, 6 by 16 cells/)).toBeVisible();
}

/** Press on a block (or one of its resize handles) at a cell, in page cells. */
async function pointerDown(ctx: Ctx, label: string, cell: [number, number], handle: string | null = null): Promise<void> {
  await ctx.browser.evaluate(({ label, cell, handle }: { label: string; cell: [number, number]; handle: string | null }) => {
    const page = document.querySelector<HTMLElement>('.le-page')!;
    const r = page.getBoundingClientRect();
    const a4 = page.dataset.paper === 'a4';
    const [w, h, right, bottom] = a4 ? [595, 842, 553, 794] : [612, 792, 570, 736];
    const cp = (right - 42 + 6) / 12;
    const rp = (bottom - 40) / 58;
    const blk = [...document.querySelectorAll<HTMLElement>('.le-blk')].find((b) => (b.getAttribute('aria-label') ?? '').startsWith(label))!;
    const target = handle ? blk.querySelector<HTMLElement>(`[data-h="${handle}"]`)! : blk;
    const hr = target.getBoundingClientRect();
    const x = handle ? hr.left + hr.width / 2 : r.left + ((42 + (cell[0] + 0.5) * cp) / w) * r.width;
    const y = handle ? hr.top + hr.height / 2 : r.top + ((40 + (cell[1] + 0.5) * rp) / h) * r.height;
    target.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true, button: 0, pointerId: 1, clientX: x, clientY: y }));
    return true;
  }, { label, cell, handle });
}

/** Move the pointer to a page cell, by `by` cells from the handle, or over the palette. */
async function pointerMove(ctx: Ctx, to: [number, number] | 'palette'): Promise<void> {
  await ctx.browser.evaluate((to: [number, number] | 'palette') => {
    let x: number;
    let y: number;
    if (to === 'palette') {
      const p = document.querySelector<HTMLElement>('nav[aria-label="Blocks"]')!.getBoundingClientRect();
      x = p.left + p.width / 2;
      y = p.top + 80;
    } else {
      const page = document.querySelector<HTMLElement>('.le-page')!;
      const r = page.getBoundingClientRect();
      const a4 = page.dataset.paper === 'a4';
      const [w, h, right, bottom] = a4 ? [595, 842, 553, 794] : [612, 792, 570, 736];
      x = r.left + ((42 + (to[0] + 0.5) * ((right - 42 + 6) / 12)) / w) * r.width;
      y = r.top + ((40 + (to[1] + 0.5) * ((bottom - 40) / 58)) / h) * r.height;
    }
    window.dispatchEvent(new PointerEvent('pointermove', { bubbles: true, pointerId: 1, clientX: x, clientY: y }));
    return true;
  }, to);
}

async function pointerUp(ctx: Ctx): Promise<void> {
  await ctx.browser.evaluate((_: null) => { window.dispatchEvent(new PointerEvent('pointerup', { bubbles: true, pointerId: 1 })); return true; }, null);
}

const ghostText = (ctx: Ctx, tone: string) => ctx.browser.evaluate((t: string) => document.querySelector(`.le-ghost[data-ghost="${t}"] .le-glb`)?.textContent ?? '', tone);
const isProvisional = async (ctx: Ctx) => /Fit measurements arrive/.test(await ctx.browser.evaluate((_: null) => document.querySelector('.le-status')?.textContent ?? '', null));

describe('#87 layout editor canvas (web mock)', { tags: ['sheet-layouts'] }, () => {
  test('adds a block from the palette with Enter and by dragging it onto a new page', async (ctx) => {
    await openEditor(ctx);
    await ctx.screen.getByRole('button', 'Add a page').tap();
    await expect(ctx.screen.getByRole('button', /^Page 6, /)).toBeVisible();
    const palette = ctx.screen.getByRole('navigation', 'Blocks');
    await palette.getByRole('button', /^Add Spell list/).press('Enter');
    await expect(ctx.screen.getByRole('group', /^Spell list, column 1, row 4, 8 by 8 cells/)).toBeVisible();
    // Drag Coins from the palette to column 1, row 20.
    await ctx.browser.evaluate((_: null) => {
      const b = document.querySelector<HTMLElement>('.le-pi[data-kind="coins"]')!.getBoundingClientRect();
      document.querySelector('.le-pi[data-kind="coins"]')!.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true, button: 0, clientX: b.left + 5, clientY: b.top + 5 }));
      return true;
    }, null);
    await pointerMove(ctx, [0, 19]);
    await expect(ctx.browser.locator('.le-chip')).toBeVisible();
    await pointerUp(ctx);
    await expect(ctx.screen.getByRole('group', /^Coins & carrying, column 1, row 20, 6 by 4 cells/)).toBeVisible();
  });

  test('moves a block by dragging; the ghost outline is the only guide and no grid is drawn', async (ctx) => {
    await openEditor(ctx);
    await portraitPage(ctx);
    const grid = await ctx.browser.evaluate((_: null) => {
      const page = document.querySelector<HTMLElement>('.le-page')!;
      const lined = getComputedStyle(page).backgroundImage !== 'none';
      return lined || page.querySelector('[class*="grid"]') ? 'drawn' : 'none';
    }, null);
    expectEqual('no grid on the page', 'none', grid);
    await pointerDown(ctx, 'Portrait', [1, 10]);
    await pointerMove(ctx, [1, 37]);
    expectEqual('the ghost shows the size', '3 × 8', await ghostText(ctx, 'ok'));
    await pointerUp(ctx);
    await expect(ctx.screen.getByRole('group', /^Portrait, column 1, row 31, 3 by 8 cells/)).toBeVisible();
  });

  test('resizes from the bottom handle; a resize into another block is refused', async (ctx) => {
    await openEditor(ctx);
    await portraitPage(ctx);
    await ctx.screen.getByRole('group', /^Portrait,/).tap();
    await pointerDown(ctx, 'Portrait', [0, 0], 's');
    await pointerMove(ctx, [1, 22]);
    await pointerUp(ctx);
    await expect(ctx.screen.getByRole('group', /^Portrait, column 1, row 4, 3 by 20 cells/)).toBeVisible();
    await pointerDown(ctx, 'Portrait', [0, 0], 'e');
    await pointerMove(ctx, [6, 12]);
    expectEqual('the refused resize names the block in the way', 'Overlaps Companion', await ghostText(ctx, 'bad'));
    await pointerUp(ctx);
    await expect(ctx.screen.getByRole('group', /^Portrait, column 1, row 4, 3 by 20 cells/)).toBeVisible();
  });

  test('swaps two blocks of the same size when the pointer is over the other one', async (ctx) => {
    await openEditor(ctx);
    await pointerDown(ctx, 'Personality', [5, 54]);
    await pointerMove(ctx, [9, 54]);
    await expect(ctx.browser.locator('.le-ghost[data-ghost="swap"]')).toBeVisible();
    await expect(ctx.browser.locator('.le-ghost[data-ghost="swap2"]')).toBeVisible();
    await expect(ctx.browser.locator('.le-ghost[data-ghost="swap"] .le-glb')).toHaveText(/^⇄ Personality: /);
    await expect(ctx.browser.locator('.le-ghost[data-ghost="swap2"] .le-glb')).toHaveText(/^Equipment: /);
    await pointerUp(ctx);
    await expect(ctx.screen.getByRole('group', /^Personality, column 9, row 53, 4 by 6 cells/)).toBeVisible();
    await expect(ctx.screen.getByRole('group', /^Equipment, column 5, row 53, 4 by 6 cells/)).toBeVisible();
    await expect(ctx.screen.getByTestId('le-toast')).toHaveText(/^Swapped Personality \(.+\) and Equipment \(.+\)\.\s*Undo/);
  });

  test('swaps into a smaller place: the rectangles are exchanged exactly, with an Undo toast', async (ctx) => {
    await openEditor(ctx);
    await pointerDown(ctx, 'Vitals', [6, 7]);
    await pointerMove(ctx, [6, 12]);
    await pointerUp(ctx);
    await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 13, 8 by 3 cells/)).toBeVisible();
    await expect(ctx.screen.getByRole('group', /^Combat stats, column 5, row 6, 8 by 7 cells/)).toBeVisible();
    const toast = ctx.screen.getByTestId('le-toast');
    await expect(toast).toHaveText(/^Swapped Vitals \(.+\) and Combat stats \(.+\)\./);
    // Only the real engine adapts arrangements (§11.2.4); the provisional stand-in keeps them, so skip this then.
    if (!(await isProvisional(ctx))) await expect(toast).toHaveText(/→/);
    await toast.getByRole('button', 'Undo').tap();
    await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 6, 8 by 7 cells/)).toBeVisible();
  });

  test('refuses a partial overlap with a hatched ghost that names the block', async (ctx) => {
    await openEditor(ctx);
    await portraitPage(ctx);
    await pointerDown(ctx, 'Portrait', [1, 10]);
    await pointerMove(ctx, [2, 25]);
    expectEqual('refused ghost label', 'Overlaps Companion (point at it to swap)', await ghostText(ctx, 'bad'));
    await pointerUp(ctx);
    await expect(ctx.screen.getByTestId('le-toast')).toHaveText(/^Cannot move: overlaps Companion\. Point at it to swap\./);
    await expect(ctx.screen.getByRole('group', /^Portrait, column 1, row 4, 3 by 8 cells/)).toBeVisible();
  });

  test('deletes by the x, by dragging to the palette and by key; each can be undone', async (ctx) => {
    await openEditor(ctx);
    await portraitPage(ctx);
    await ctx.screen.getByRole('group', /^Portrait,/).tap();
    await ctx.screen.getByRole('button', 'Remove Portrait').tap();
    await expect(ctx.screen.getByRole('group', /^Portrait,/)).toBeHidden();
    await expect(ctx.screen.getByTestId('le-toast')).toHaveText(/^Removed Portrait\./);
    await ctx.screen.getByTestId('le-toast').getByRole('button', 'Undo').tap();
    await expect(ctx.screen.getByRole('group', /^Portrait,/)).toBeVisible();

    await pointerDown(ctx, 'Companion', [6, 8]);
    await pointerMove(ctx, 'palette');
    await expect(ctx.screen.getByText('Drop here to remove Companion')).toBeVisible();
    await pointerUp(ctx);
    await expect(ctx.screen.getByRole('group', /^Companion,/)).toBeHidden();
    await ctx.browser.keyboard.press('Control+z');
    await expect(ctx.screen.getByRole('group', /^Companion,/)).toBeVisible();

    await ctx.browser.evaluate((_: null) => { [...document.querySelectorAll<HTMLElement>('.le-blk')].find((b) => b.getAttribute('aria-label')?.startsWith('Portrait'))?.focus(); return true; }, null);
    await ctx.browser.keyboard.press('Delete');
    await expect(ctx.screen.getByTestId('le-live')).toHaveText('Portrait removed. Ctrl+Z to undo.');
  });
});
