import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { bootToHome, expectEqual } from '../../support/index.js';
import { openCharacterTile } from '../../support/flows-b.js';

// #87 (sheet layouts, hidden switch `?sheetLayouts=1`) on the web mock at desktop size: the Sheet page shows the layout
// picker with the Classic switch, this character's design and the art slider. The design menu lists Auto with what it
// picks, the general design, then each class followed by its expansions; picking one stores it on the character. The
// Classic switch puts the Classic layout in use and replaces the slider with "Classic: black and white". Deterministic.

async function openSheet(ctx: Parameters<typeof bootToHome>[0] & Parameters<typeof openCharacterTile>[0]): Promise<void> {
  await bootToHome(ctx, '/?sheetLayouts=1#/characters');
  await openCharacterTile(ctx, 'Brannoc Ironvale');
  await ctx.browser.evaluate((_: null) => { location.hash = '#/sheet'; return true; }, null);
  await expect(ctx.screen.getByRole('group', 'Layout and design')).toBeVisible();
}

describe('#87 design picker on the Sheet page (web mock)', { tags: ['sheet-layouts'] }, () => {
  test('lists the designs grouped by class and stores the pick', async (ctx) => {
    await openSheet(ctx);
    const group = ctx.screen.getByRole('group', 'Layout and design');
    await expect(group.getByRole('slider', 'Art amount')).toBeVisible();
    // Seeded characters keep the general design (§9.2: characters from before 1.6).
    await group.getByRole('button', /Design \(this character\)/).tap();
    const menu = ctx.screen.getByRole('menu', 'Design (this character)');
    await expect(menu).toBeVisible();
    const order = await ctx.browser.evaluate((_: null) =>
      [...document.querySelectorAll('[role="menu"] [role="menuitemradio"]')].map((b) => b.getAttribute('data-value') ?? b.textContent ?? ''), null);
    expectEqual('Auto comes first', 'yes', /^Auto/.test(order[0] ?? '') ? 'yes' : order[0] ?? '');
    expectEqual('then the general design', 'yes', /Borealis/.test(order[1] ?? '') ? 'yes' : order[1] ?? '');
    const checked = await ctx.browser.evaluate((_: null) => document.querySelector('[role="menuitemradio"][aria-checked="true"]')?.textContent ?? '', null);
    expectEqual('the seeded character uses the general design', 'yes', /^Borealis/.test(checked) ? 'yes' : checked);

    await menu.getByRole('menuitemradio', /^Wizard/).first().tap();
    await expect(menu).toBeHidden();
    await expect(group.getByRole('button', /Design \(this character\)/)).toHaveText(/Wizard/);
  });

  test('the Classic switch swaps the art slider for black and white', async (ctx) => {
    await openSheet(ctx);
    const group = ctx.screen.getByRole('group', 'Layout and design');
    await group.getByRole('switch', 'Classic').tap();
    await expect(group.getByText('Classic: black and white')).toBeVisible();
    await expect(group.getByRole('slider', 'Art amount')).toBeHidden();
    await expect(group.getByRole('button', /Layout \(all characters\)/)).toHaveText(/Classic/);
    await expect(ctx.screen.getByRole('button', 'Edit layout')).toBeVisible();
  });
});
