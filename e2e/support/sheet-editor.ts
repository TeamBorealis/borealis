import { expect } from 'e2e';
import { bootToHome } from './boot.js';
import { openCharacterTile } from './flows-b.js';

// #87 layout editor (§11 redesign) helpers for the web mock, hidden switch `?sheetLayouts=1`. The editor is the Sheet page
// with the sheet made editable: the left column ("Layout editor") holds the layout picker with its ⋯ menu, Classic, the
// design and art amount, Add block, undo, redo and Done; the pane stacks every page, with a rail of pages at its right
// edge. Brannoc is a 2014 character, so the editor opens the Borealis 2014 layout (5 pages).

export type EditorCtx = Parameters<typeof bootToHome>[0] & Parameters<typeof openCharacterTile>[0];

/** The Sheet page of Brannoc with the switch on. */
export async function openSheet(ctx: EditorCtx): Promise<void> {
  await bootToHome(ctx, '/?sheetLayouts=1#/characters');
  await openCharacterTile(ctx, 'Brannoc Ironvale');
  await ctx.browser.evaluate((_: null) => { location.hash = '#/sheet'; return true; }, null);
  await expect(ctx.screen.getByRole('button', 'Edit layout')).toBeVisible();
}

export async function openEditor(ctx: EditorCtx): Promise<void> {
  await openSheet(ctx);
  await ctx.screen.getByRole('button', 'Edit layout').tap();
  await expect(ctx.screen.getByRole('complementary', 'Layout editor')).toBeVisible();
  await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 6/)).toBeVisible();
}

/** Run an item of the ⋯ menu beside the layout picker. */
export async function menu(ctx: EditorCtx, item: string | RegExp): Promise<void> {
  await ctx.screen.getByRole('button', 'Layout menu').tap();
  await ctx.screen.getByRole('menu', 'Layout menu').getByRole('menuitem', item).tap();
}

/** Add block: search for a block and press Enter (it goes to the first free space of the current page). */
export async function addBlock(ctx: EditorCtx, name: string): Promise<void> {
  await ctx.screen.getByRole('button', 'Add block').tap();
  await ctx.screen.getByLabel('Search blocks').fill(name);
  await ctx.browser.keyboard.press('Enter');
}

/** Focus the first block (in page order) whose name starts with `label`. */
export async function focusBlock(ctx: EditorCtx, label: string): Promise<void> {
  await ctx.browser.evaluate((l: string) => {
    [...document.querySelectorAll<HTMLElement>('.le-blk')].find((b) => (b.getAttribute('aria-label') ?? '').startsWith(l))?.focus();
    return true;
  }, label);
}

export async function removeBlock(ctx: EditorCtx, label: string): Promise<void> {
  await focusBlock(ctx, label);
  await ctx.browser.keyboard.press('Delete');
}

export const live = (ctx: EditorCtx) => ctx.screen.getByTestId('le-live');
