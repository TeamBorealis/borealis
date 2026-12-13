import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { bootToHome } from '../../support/index.js';
import { openCharacterTile } from '../../support/flows-b.js';

// #87 layout editor keyboard (§11.2.7, §15) on the web mock: blocks take focus in reading order; arrows move one cell,
// Shift+arrows resize, Alt+arrows swap with the nearest neighbour; refused moves say why and how to swap; Delete removes;
// Enter goes to the inspector; Ctrl+Z / Ctrl+Shift+Z undo and redo. Every change is spoken in the live region with
// 1-based columns and rows and "&" read as "and". Brannoc is a 2014 character (Borealis 2014 layout).

type Ctx = Parameters<typeof bootToHome>[0] & Parameters<typeof openCharacterTile>[0];

async function openEditor(ctx: Ctx): Promise<void> {
  await bootToHome(ctx, '/?sheetLayouts=1#/characters');
  await openCharacterTile(ctx, 'Brannoc Ironvale');
  await ctx.browser.evaluate((_: null) => { location.hash = '#/sheet'; return true; }, null);
  await ctx.screen.getByRole('button', 'Edit layout').tap();
  await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 6/)).toBeVisible();
}

async function focusBlock(ctx: Ctx, label: string): Promise<void> {
  await ctx.browser.evaluate((l: string) => {
    [...document.querySelectorAll<HTMLElement>('.le-blk')].find((b) => (b.getAttribute('aria-label') ?? '').startsWith(l))?.focus();
    return true;
  }, label);
}

const live = (ctx: Ctx) => ctx.screen.getByTestId('le-live');

/** Waits (up to 5 s) until the focused element is a `tag` with this text. */
async function waitForFocus(ctx: Ctx, tag: string, text: string): Promise<void> {
  let got = '';
  for (let i = 0; i < 50; i++) {
    got = await ctx.browser.evaluate((t: string) => {
      const a = document.activeElement;
      return a && a.tagName === t ? a.textContent ?? '' : `${a?.tagName ?? 'none'}: ${a?.textContent?.slice(0, 40) ?? ''}`;
    }, tag);
    if (got === text) return;
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`expected focus on the ${tag} "${text}", got ${got}`);
}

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

  test('Enter opens the options; Delete removes with "and" spoken for "&"', async (ctx) => {
    await openEditor(ctx);
    await focusBlock(ctx, 'Features & traits');
    await ctx.browser.keyboard.press('Enter');
    await waitForFocus(ctx, 'H2', 'Features & traits');
    await focusBlock(ctx, 'Features & traits');
    await ctx.browser.keyboard.press('Delete');
    await expect(live(ctx)).toHaveText('Features and traits removed. Ctrl+Z to undo.');
  });
});
