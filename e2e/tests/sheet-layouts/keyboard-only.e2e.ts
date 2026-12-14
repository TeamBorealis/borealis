import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { AxeReport } from '../../support/axe.js';
import { type EditorCtx as Ctx, live, openSheet } from '../../support/sheet-editor.js';

// #87 §20 "keyboard-only script" (M6/M8, §11 redesign) and the §15 axe pass, on the web mock. From the Sheet page on,
// nothing but the keyboard: Tab to Edit layout; refuse, swap and undo a block; Enter to its bar and Esc back; remove and
// restore one; add a page from the ⋯ menu, a block from Add block, move and resize it; Save as (named in the dialog); pick a
// design from the menu; set the art amount with Home / End; Done. Every step is checked in the live region. axe (critical
// and serious, support/axe.ts) runs over the editor, Add block, the ⋯ menu, the design menu and the Save dialog.

/** Most Tab presses to reach a control (the left column, every page's blocks and the rail). */
const MAX_TABS = 200;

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

/** Press a key until the focused element's name matches (menus: arrows). */
async function arrowTo(ctx: Ctx, name: RegExp, key = 'ArrowDown'): Promise<void> {
  for (let i = 0; i < 40; i++) {
    if (name.test(await focusedName(ctx))) return;
    await ctx.browser.keyboard.press(key);
  }
  throw new Error(`${key} never reached ${name} (last: ${await focusedName(ctx)})`);
}

/** Wait (up to 3 s) until the focus is on an element whose name matches. */
async function focusOn(ctx: Ctx, name: RegExp): Promise<void> {
  for (let i = 0; i < 30; i++) {
    if (name.test(await focusedName(ctx))) return;
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`the focus never reached ${name} (last: ${await focusedName(ctx)})`);
}

const press = (ctx: Ctx, key: string) => ctx.browser.keyboard.press(key);

describe('#87 layout editor keyboard-only script (web mock)', { tags: ['sheet-layouts'] }, () => {
  test('every editor action without a pointer, announced; axe finds nothing critical or serious', { timeout: 240_000 }, async (ctx) => {
    const axe = new AxeReport();
    await openSheet(ctx);
    await ctx.browser.evaluate((_: null) => { (document.activeElement as HTMLElement | null)?.blur(); return true; }, null);
    await tabTo(ctx, /^Edit layout$/);
    await press(ctx, 'Enter');
    await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 6/)).toBeVisible();
    await expect(ctx.browser.locator('.le-status')).toHaveText(/Prints \d+ /);
    await axe.check(ctx, 'editor', '.le-root');

    // Refuse, swap, undo.
    await tabTo(ctx, /^Vitals, column 5, row 6/);
    await press(ctx, 'ArrowUp');
    await expect(live(ctx)).toHaveText('Cannot move: overlaps Character header. Alt+arrow swaps them.');
    await press(ctx, 'Alt+ArrowDown');
    await expect(live(ctx)).toHaveText(/^Swapped Vitals \(.+\) and Combat stats \(.+\)\.$/);
    await press(ctx, 'Control+z');
    await expect(live(ctx)).toHaveText('Undone.');
    await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 6, 8 by 7 cells/)).toBeVisible();

    // Enter reaches the block's bar; Esc comes back to the block.
    await tabTo(ctx, /^Vitals, /);
    await press(ctx, 'Enter');
    await expect(ctx.screen.getByRole('toolbar', 'Vitals')).toBeVisible();
    await focusOn(ctx, /^Arrangement: /);
    await press(ctx, 'Escape');
    await focusOn(ctx, /^Vitals, /);

    // Remove and restore.
    await tabTo(ctx, /^Equipment, column 9, row 53/);
    await press(ctx, 'Delete');
    await expect(live(ctx)).toHaveText('Equipment removed. Ctrl+Z to undo.');
    await press(ctx, 'Control+z');
    await expect(ctx.screen.getByRole('group', /^Equipment, column 9, row 53/)).toBeVisible();

    // A new page from the ⋯ menu, a block from Add block, then move and resize it.
    await tabTo(ctx, /^Layout menu$/, true);
    await press(ctx, 'Enter');
    await expect(ctx.screen.getByRole('menu', 'Layout menu')).toBeVisible();
    await axe.check(ctx, 'layout menu', '.le-root');
    await arrowTo(ctx, /^Add a page$/);
    await press(ctx, 'Enter');
    await expect(live(ctx)).toHaveText(/^Page \d+ added\.$/);
    await tabTo(ctx, /^Add block$/);
    await press(ctx, 'Enter');
    await expect(ctx.screen.getByRole('listbox', 'Blocks')).toBeVisible();
    await axe.check(ctx, 'Add block', '.le-root');
    await ctx.screen.getByLabel('Search blocks').fill('Portrait');
    await press(ctx, 'Enter');
    await expect(live(ctx)).toHaveText('Portrait added at column 1, row 4. 3 by 8 cells.');
    await press(ctx, 'ArrowRight');
    await expect(live(ctx)).toHaveText('Portrait moved to column 2, row 4. 3 by 8 cells.');
    await press(ctx, 'Shift+ArrowDown');
    await expect(live(ctx)).toHaveText('Portrait resized at column 2, row 4. 3 by 9 cells.');

    // Save as (the name dialog takes Enter): the copy is put in use.
    await press(ctx, 'Control+Shift+S');
    await expect(ctx.screen.getByRole('dialog', 'Save layout as')).toBeVisible();
    await axe.check(ctx, 'Save layout as');
    await press(ctx, 'Enter');
    await expect(live(ctx)).toHaveText('Saved as "Borealis (edited)" in My layouts.');

    // The design menu: arrows move, Enter picks, the choice is spoken.
    await tabTo(ctx, /^Design /, true);
    await press(ctx, 'ArrowDown');
    await expect(ctx.screen.getByRole('menu', 'Design (this character)')).toBeVisible();
    await axe.check(ctx, 'design menu', '.le-root');
    await arrowTo(ctx, /^Wizard/);
    await press(ctx, 'Enter');
    await expect(live(ctx)).toHaveText('Design: Wizard.');

    // The art slider: Home / End, the value spoken with the ink-use line.
    await tabTo(ctx, /^Art amount$/);
    const slider = ctx.screen.getByRole('complementary', 'Layout editor').getByRole('slider', 'Art amount');
    await press(ctx, 'End');
    await expect(slider).toHaveAttribute('aria-valuetext', /^100, Rich\. Ink use: /);
    await press(ctx, 'Home');
    await expect(slider).toHaveAttribute('aria-valuetext', /^0, Plain/);

    // Done: everything is saved, so the editor goes back to the preview at once.
    await tabTo(ctx, /^Done$/);
    await press(ctx, 'Enter');
    await expect(ctx.screen.getByRole('complementary', 'Layout editor')).toBeHidden();
    await expect(ctx.screen.getByRole('button', 'Edit layout')).toBeVisible();
    axe.assertClean();
  });
});
