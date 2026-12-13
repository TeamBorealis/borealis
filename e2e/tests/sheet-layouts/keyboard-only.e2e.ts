import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { bootToHome, expectEqual } from '../../support/index.js';
import { openCharacterTile } from '../../support/flows-b.js';
import { AxeReport } from '../../support/axe.js';

// #87 §20 "keyboard-only script" (M6/M8) and the §15 axe pass, on the web mock. From the Sheet page on, nothing but the
// keyboard: Tab to Edit layout; refuse, swap and undo a block; remove and restore one; add a page, add a block from the
// palette with Enter, move and resize it; Save (named in the dialog), Set as default; pick a design from the menu; set the
// art amount with Home / End; close. Every step is checked in the live region. axe (critical and serious, support/axe.ts)
// runs over the editor, its open design menu and the Save dialog. Brannoc is a 2014 character (Borealis 2014 layout).

type Ctx = Parameters<typeof bootToHome>[0] & Parameters<typeof openCharacterTile>[0];

/** Most Tab presses to reach a control (the toolbar, the 24 palette kinds, the page strip and a page of blocks). */
const MAX_TABS = 160;

/** The focused element's name as a user hears it: its label, else its text. */
const focusedName = (ctx: Ctx): Promise<string> => ctx.browser.evaluate((_: null) => {
  const a = document.activeElement as HTMLElement | null;
  if (!a) return '';
  const label = a.getAttribute('aria-label');
  if (label) return label;
  const by = a.getAttribute('aria-labelledby');
  if (by) return by.split(' ').map((id) => document.getElementById(id)?.textContent ?? '').join(' ').trim();
  const own = (a as HTMLInputElement).labels?.[0]?.textContent;
  return (own ?? a.textContent ?? '').trim();
}, null);

/** Press Tab (or Shift+Tab, `back`) until the focused element's name matches; fails after MAX_TABS presses. */
async function tabTo(ctx: Ctx, name: RegExp, back = false): Promise<void> {
  for (let i = 0; i < MAX_TABS; i++) {
    if (name.test(await focusedName(ctx))) return;
    await ctx.browser.keyboard.press(back ? 'Shift+Tab' : 'Tab');
  }
  throw new Error(`Tab never reached ${name} (last: ${await focusedName(ctx)})`);
}

const live = (ctx: Ctx) => ctx.screen.getByTestId('le-live');
const press = (ctx: Ctx, key: string) => ctx.browser.keyboard.press(key);

async function openSheet(ctx: Ctx): Promise<void> {
  await bootToHome(ctx, '/?sheetLayouts=1#/characters');
  await openCharacterTile(ctx, 'Brannoc Ironvale');
  await ctx.browser.evaluate((_: null) => { location.hash = '#/sheet'; (document.activeElement as HTMLElement | null)?.blur(); return true; }, null);
  await expect(ctx.screen.getByRole('button', 'Edit layout')).toBeVisible();
}

describe('#87 layout editor keyboard-only script (web mock)', { tags: ['sheet-layouts'] }, () => {
  test('every editor action without a pointer, announced; axe finds nothing critical or serious', { timeout: 240_000 }, async (ctx) => {
    const axe = new AxeReport();
    await openSheet(ctx);
    await tabTo(ctx, /^Edit layout$/);
    await press(ctx, 'Enter');
    await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 6/)).toBeVisible();
    await axe.check(ctx, 'editor', '.le-root');
    // The status bar keeps its own row at the bottom (it was squashed to 1 px when no error banner showed).
    const bar = await ctx.browser.evaluate((_: null) => {
      const r = document.querySelector('.le-status')!.getBoundingClientRect();
      return { h: Math.round(r.height), gap: Math.round(window.innerHeight - r.bottom) };
    }, null);
    expectEqual('the status bar is 26 px high at the bottom', '26/0', `${bar.h}/${bar.gap}`);
    await expect(ctx.browser.locator('.le-status')).toHaveText(/Prints \d+ pages?/);

    // Refuse, swap, undo.
    await tabTo(ctx, /^Vitals, column 5, row 6/);
    await press(ctx, 'ArrowUp');
    await expect(live(ctx)).toHaveText('Cannot move: overlaps Character header. Alt+arrow swaps them.');
    await press(ctx, 'Alt+ArrowDown');
    await expect(live(ctx)).toHaveText(/^Swapped Vitals \(.+\) and Combat stats \(.+\)\.$/);
    await press(ctx, 'Control+z');
    await expect(live(ctx)).toHaveText('Undone.');
    await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 6, 8 by 7 cells/)).toBeVisible();

    // Enter opens the block's options.
    await tabTo(ctx, /^Vitals, /);
    await press(ctx, 'Enter');
    await expect(ctx.screen.getByRole('heading', 'Vitals')).toBeVisible();

    // Remove and restore (the blocks are before the inspector).
    await tabTo(ctx, /^Equipment, /, true);
    await press(ctx, 'Delete');
    await expect(live(ctx)).toHaveText('Equipment removed. Ctrl+Z to undo.');
    await expect(ctx.screen.getByRole('group', /^Equipment, /)).toBeHidden();
    await press(ctx, 'Control+z');
    await expect(ctx.screen.getByRole('group', /^Equipment, /)).toBeVisible();

    // A new page, a block from the palette, then move and resize it.
    await tabTo(ctx, /^Add a page$/, true);
    await press(ctx, 'Enter');
    await expect(live(ctx)).toHaveText(/^Page \d+ added\.$/);
    await tabTo(ctx, /^Add Portrait/, true);
    await press(ctx, 'Enter');
    await expect(live(ctx)).toHaveText('Portrait added at column 1, row 4. 3 by 8 cells.');
    await press(ctx, 'ArrowRight');
    await expect(live(ctx)).toHaveText('Portrait moved to column 2, row 4. 3 by 8 cells.');
    await press(ctx, 'Shift+ArrowDown');
    await expect(live(ctx)).toHaveText('Portrait resized at column 2, row 4. 3 by 9 cells.');

    // Save a copy of the built-in (the name dialog takes Enter), then make it the default.
    await tabTo(ctx, /^Save$/, true);
    await press(ctx, 'Enter');
    await expect(ctx.screen.getByRole('dialog', 'Save layout as')).toBeVisible();
    await axe.check(ctx, 'Save layout as');
    await press(ctx, 'Enter');
    await expect(live(ctx)).toHaveText('Saved as "Borealis (edited)" in My layouts.');
    await tabTo(ctx, /^Set as default$/);
    await press(ctx, 'Enter');
    await expect(live(ctx)).toHaveText('Every character\'s sheet now uses "Borealis (edited)".');

    // The design menu: arrows move, Enter picks, the choice is spoken.
    await tabTo(ctx, /^Design /);
    await press(ctx, 'ArrowDown');
    await expect(ctx.screen.getByRole('menu', 'Design')).toBeVisible();
    await axe.check(ctx, 'design menu', '.le-root');
    for (let i = 0; i < 40 && !/^Wizard/.test(await focusedName(ctx)); i++) await press(ctx, 'ArrowDown');
    await press(ctx, 'Enter');
    await expect(live(ctx)).toHaveText('Design: Wizard.');

    // The art slider: Home / End, the value spoken with the ink-use line.
    await tabTo(ctx, /^Art amount$/);
    await press(ctx, 'End');
    await expect(ctx.browser.locator('#le-art-bar')).toHaveAttribute('aria-valuetext', /^100, Rich\. Ink use: /);
    await press(ctx, 'Home');
    await expect(ctx.browser.locator('#le-art-bar')).toHaveAttribute('aria-valuetext', /^0, Plain/);

    // Close: everything is saved, so the editor closes at once.
    await tabTo(ctx, /^Close$/);
    await press(ctx, 'Enter');
    await expect(ctx.screen.getByRole('toolbar', 'Layout editor')).toBeHidden();
    await expect(ctx.screen.getByRole('button', 'Edit layout')).toBeVisible();
    axe.assertClean();
  });
});
