import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { type EditorCtx as Ctx, focusBlock, live, openEditor } from '../../support/sheet-editor.js';

// #87 layout editor keyboard (§11.2.7, §15, §11 redesign) on the web mock: blocks take focus in reading order; arrows move
// one cell, Shift+arrows resize, Alt+arrows swap with the nearest neighbour; refused moves say why and how to swap; Delete
// removes; Enter goes to the block's bar and Esc comes back; Ctrl+Z / Ctrl+Shift+Z undo and redo; Ctrl with + / − / 0
// zooms. Every change is spoken in the live region with 1-based columns and rows and "&" read as "and". Brannoc is a 2014
// character (Borealis 2014 layout).

/** Waits (up to 5 s) until `read` gives `want` (or, with `not`, anything else); returns the last value. */
async function until(read: () => Promise<string>, want: string, not = false): Promise<string> {
  let got = '';
  for (let i = 0; i < 50; i++) {
    got = await read();
    if ((got === want) !== not) return got;
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`expected ${not ? 'anything but ' : ''}"${want}", got "${got}"`);
}

/** The focused element: the bar it is in (its block's name), else its own name. */
const focused = (ctx: Ctx) => ctx.browser.evaluate((_: null) => {
  const a = document.activeElement;
  const bar = a?.closest('.le-bar');
  return bar ? `bar: ${bar.getAttribute('aria-label')}` : a?.getAttribute('aria-label') ?? a?.tagName ?? 'none';
}, null);

describe('#87 layout editor keyboard (web mock)', { tags: ['sheet-layouts'] }, () => {
  test('Tab reaches the blocks in reading order', async (ctx) => {
    await openEditor(ctx);
    await focusBlock(ctx, 'Character header');
    await ctx.browser.keyboard.press('Tab');
    const next = await ctx.browser.evaluate((_: null) => document.activeElement?.getAttribute('aria-label') ?? '', null);
    if (!next.startsWith('Ability scores')) throw new Error(`expected Ability scores after the header, got ${next}`);
  });

  test('arrows move; a refused move names the block and the Alt+arrow swap', async (ctx) => {
    await openEditor(ctx);
    await focusBlock(ctx, 'Vitals');
    await ctx.browser.keyboard.press('ArrowUp');
    await expect(live(ctx)).toHaveText('Cannot move: overlaps Character header. Alt+arrow swaps them.');
    await focusBlock(ctx, 'Equipment');
    await ctx.browser.keyboard.press('ArrowLeft');
    await expect(live(ctx)).toHaveText('Cannot move: overlaps Personality. Alt+arrow swaps them.');
    await ctx.browser.keyboard.press('Shift+ArrowUp');
    await expect(live(ctx)).toHaveText('Equipment resized at column 9, row 53. 4 by 5 cells.');
    await ctx.browser.keyboard.press('ArrowDown');
    await expect(live(ctx)).toHaveText('Equipment moved to column 9, row 54. 4 by 5 cells.');
  });

  test('Alt+arrow swaps with the neighbour; one Ctrl+Z undoes the whole swap; Ctrl+Shift+Z redoes it', async (ctx) => {
    await openEditor(ctx);
    await focusBlock(ctx, 'Vitals');
    await ctx.browser.keyboard.press('Alt+ArrowDown');
    await expect(live(ctx)).toHaveText(/^Swapped Vitals \(.+\) and Combat stats \(.+\)\.$/);
    await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 13, 8 by 3 cells/)).toBeVisible();
    await ctx.browser.keyboard.press('Control+z');
    await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 6, 8 by 7 cells/)).toBeVisible();
    await expect(ctx.screen.getByRole('group', /^Combat stats, column 5, row 13, 8 by 3 cells/)).toBeVisible();
    await ctx.browser.keyboard.press('Control+Shift+z');
    await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 13, 8 by 3 cells/)).toBeVisible();
  });

  test('Alt+arrow with nothing there says so', async (ctx) => {
    await openEditor(ctx);
    await focusBlock(ctx, 'Character header');
    await ctx.browser.keyboard.press('Alt+ArrowUp');
    await expect(live(ctx)).toHaveText('No block in that direction.');
  });

  test('Enter goes to the bar and Esc back to the block; Delete removes with "and" spoken for "&"', async (ctx) => {
    await openEditor(ctx);
    await focusBlock(ctx, 'Features & traits');
    await ctx.browser.keyboard.press('Enter');
    await until(() => focused(ctx), 'bar: Features & traits');
    await ctx.browser.keyboard.press('Escape');
    const back = await until(async () => (await focused(ctx)).split(',')[0] ?? '', 'Features & traits');
    if (back !== 'Features & traits') throw new Error(back);
    await ctx.browser.keyboard.press('Delete');
    await expect(live(ctx)).toHaveText('Features and traits removed. Ctrl+Z to undo.');
  });

  test('Ctrl with + and 0 zooms in and fits the page again', async (ctx) => {
    await openEditor(ctx);
    await focusBlock(ctx, 'Vitals');
    const scale = () => ctx.browser.evaluate((_: null) => document.querySelector<HTMLElement>('.le-page')!.style.transform, null);
    const fit = await scale();
    await ctx.browser.keyboard.press('Control+=');
    await until(scale, fit, true);
    await ctx.browser.keyboard.press('Control+0');
    await until(scale, fit);
  });
});
