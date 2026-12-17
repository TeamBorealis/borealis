import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { AxeReport } from '../../support/axe.js';
import { type EditorCtx as Ctx, focusBlock, live, openEditor, openSheet } from '../../support/sheet-editor.js';

// #87 accessibility pass for 1.6 (specs/sheet-layout-editor/a11y-pass-1.6.md): what the M8 pass predates. The redesigned
// editor's More panel and frame tiles, the Undo button, the arrangement menu's focus ring and the shared layout picker by
// keyboard, with axe on each; then the editor chrome's text contrast (axe `color-contrast` only, which the app-wide check
// leaves out for U7) in the app's dark and light themes, on the white page and on the Dark sheet theme's page.

/** The focused element's name as a user hears it: its label, else its text. */
const focusedName = (ctx: Ctx): Promise<string> => ctx.browser.evaluate((_: null) => {
  const a = document.activeElement as HTMLElement | null;
  if (!a) return '';
  const label = a.getAttribute('aria-label');
  if (label) return label;
  const by = a.getAttribute('aria-labelledby');
  if (by) return by.split(' ').map((id) => document.getElementById(id)?.textContent ?? '').join(' ').trim();
  return (a.textContent ?? '').trim();
}, null);

/** Press a key until the focused element's name matches; fails after 60 presses. */
async function pressTo(ctx: Ctx, name: RegExp, key = 'Tab'): Promise<void> {
  for (let i = 0; i < 60; i++) {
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

/** The layout picker's button in the editor's column (the ⋯ menu beside it has the same look). */
const PICKER = '.le-col .sl-layout .sl-pick-btn:not(.le-menu-btn)';

/** The focused element draws a visible ring: an outline or an inset box shadow at least 2 px wide. */
const focusRing = (ctx: Ctx): Promise<string> => ctx.browser.evaluate((_: null) => {
  const a = document.activeElement as HTMLElement | null;
  if (!a) return 'nothing focused';
  const cs = getComputedStyle(a);
  if (cs.outlineStyle !== 'none' && parseFloat(cs.outlineWidth) >= 2) return 'ring';
  if (/0px 0px 0px 2px inset/.test(cs.boxShadow)) return 'ring';
  return `no ring on ${a.getAttribute('aria-label') ?? a.textContent?.trim()}: outline ${cs.outlineStyle} ${cs.outlineWidth}, shadow ${cs.boxShadow}`;
}, null);

/** Settings > Character Sheet > THEME: Dark, saved. */
async function darkSheet(ctx: Ctx): Promise<void> {
  await ctx.screen.getByRole('menuitem', 'View').tap();
  await ctx.screen.getByRole('menuitem', /^Application settings/i).tap();
  await expect(ctx.screen.getByRole('dialog', 'Application Settings')).toBeVisible();
  await ctx.screen.getByRole('tab', /Character Sheet/i).tap();
  await ctx.screen.getByLabel('THEME').selectOption('Dark');
  await ctx.screen.getByRole('dialog', 'Application Settings').getByRole('button', 'Save').tap();
  await expect(ctx.screen.getByRole('dialog', 'Application Settings')).toBeHidden();
}

/** The app's theme, as Settings > Appearance sets it (the tokens follow the attribute). */
const appTheme = (ctx: Ctx, theme: 'light' | 'dark') => ctx.browser.evaluate((t: string) => {
  document.documentElement.setAttribute('data-theme', t);
  return true;
}, theme);

/** Contrast checks on the editor: closed, with the selected block's More open, and with the layout picker open. */
async function checkChrome(ctx: Ctx, axe: AxeReport, label: string): Promise<void> {
  await axe.check(ctx, `${label}: editor`, '.le-root');
  await focusBlock(ctx, 'Vitals');
  await press(ctx, 'Enter');
  await focusOn(ctx, /^Arrangement: /);
  await ctx.screen.getByRole('button', 'More options for Vitals').tap();
  await expect(ctx.screen.getByRole('group', 'Frame')).toBeVisible();
  await axe.check(ctx, `${label}: More`, '.le-root');
  await press(ctx, 'Escape');
  await ctx.browser.locator(PICKER).tap();
  await expect(ctx.screen.getByRole('listbox', 'Layout (all characters)')).toBeVisible();
  await axe.check(ctx, `${label}: layout picker`, '.le-root');
  await press(ctx, 'Escape');
}

describe('#87 1.6 accessibility pass (web mock)', { tags: ['sheet-layouts'] }, () => {
  test('More, the frame tiles, Undo, the arrangement menu and the layout picker work from the keyboard', { timeout: 180_000 }, async (ctx) => {
    const axe = new AxeReport();
    await openEditor(ctx);

    // More: Enter on a block reaches its bar, Tab to More, Enter opens it; Tab reaches the frame tiles, Space picks one.
    await focusBlock(ctx, 'Vitals');
    await press(ctx, 'Enter');
    await focusOn(ctx, /^Arrangement: /);
    await press(ctx, 'Tab');
    await focusOn(ctx, /^More options for Vitals$/);
    await press(ctx, 'Enter');
    const frame = ctx.screen.getByRole('group', 'Frame');
    await expect(frame).toBeVisible();
    await axe.check(ctx, 'More', '.le-root');
    await pressTo(ctx, /^Card$/);
    if ((await focusRing(ctx)) !== 'ring') throw new Error(await focusRing(ctx));
    await press(ctx, ' ');
    await expect(frame.getByRole('button', 'Card')).toHaveAttribute('aria-pressed', 'true');
    await expect(frame.getByRole('button', 'Open')).toHaveAttribute('aria-pressed', 'false');
    // Escape closes More and puts the focus back on the block.
    await press(ctx, 'Escape');
    await focusOn(ctx, /^Vitals, /);
    await expect(frame).toBeHidden();

    // Undo from the left column's button: the frame change is undone and said.
    await pressTo(ctx, /^Undo$/, 'Shift+Tab');
    if ((await focusRing(ctx)) !== 'ring') throw new Error(await focusRing(ctx));
    await press(ctx, 'Enter');
    await expect(live(ctx)).toHaveText('Undone.');

    // The arrangement menu: its focused item shows the 2 px gold ring (the app's highlight alone is 1.2:1), Escape goes back.
    await focusBlock(ctx, 'Vitals');
    await press(ctx, 'Enter');
    await focusOn(ctx, /^Arrangement: /);
    await press(ctx, 'Enter');
    await expect(ctx.screen.getByRole('menu', 'Arrangement')).toBeVisible();
    await press(ctx, 'ArrowDown');
    if ((await focusRing(ctx)) !== 'ring') throw new Error(await focusRing(ctx));
    await axe.check(ctx, 'arrangement menu', '.le-root');
    await press(ctx, 'Escape');
    await focusOn(ctx, /^Arrangement: /);

    // The layout picker: ArrowDown opens it on the layout in use, Escape closes it back to its button, Enter picks.
    await ctx.browser.evaluate((sel: string) => { document.querySelector<HTMLElement>(sel)?.focus(); return true; }, PICKER);
    await press(ctx, 'ArrowDown');
    const list = ctx.screen.getByRole('listbox', 'Layout (all characters)');
    await expect(list).toBeVisible();
    await focusOn(ctx, /^Borealis/);
    await axe.check(ctx, 'layout picker', '.le-root');
    await press(ctx, 'Escape');
    await expect(list).toBeHidden();
    await focusOn(ctx, /Borealis$/);
    await press(ctx, 'ArrowDown');
    await focusOn(ctx, /^Borealis/);
    await press(ctx, 'ArrowDown');
    await focusOn(ctx, /^Compact/);
    await press(ctx, 'Enter');
    await expect(live(ctx)).toHaveText('Every character\'s sheet now uses "Compact (one page)".');
    await focusOn(ctx, /Compact \(one page\)$/);
    axe.assertClean();
  });

  test('the editor chrome reads at 4.5:1 in the dark and light app themes, on the white and the Dark page', { timeout: 240_000 }, async (ctx) => {
    const contrast = new AxeReport({ rules: ['color-contrast'] });
    await openSheet(ctx);
    await appTheme(ctx, 'light');
    await contrast.check(ctx, 'light app theme: Sheet page', '.v4-sheet');
    await ctx.screen.getByRole('button', 'Edit layout').tap();
    await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 6/)).toBeVisible();
    await checkChrome(ctx, contrast, 'light app theme, white page');
    await appTheme(ctx, 'dark');
    await checkChrome(ctx, contrast, 'dark app theme, white page');
    await ctx.screen.getByRole('button', 'Done').tap();
    await expect(ctx.screen.getByRole('button', 'Edit layout')).toBeVisible();

    await darkSheet(ctx);
    await ctx.screen.getByRole('button', 'Edit layout').tap();
    await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 6/)).toBeVisible();
    await expect(ctx.browser.locator('.le-stage.dark').first()).toBeVisible();
    await checkChrome(ctx, contrast, 'dark app theme, Dark page');
    await appTheme(ctx, 'light');
    await checkChrome(ctx, contrast, 'light app theme, Dark page');
    contrast.assertClean();
  });
});
