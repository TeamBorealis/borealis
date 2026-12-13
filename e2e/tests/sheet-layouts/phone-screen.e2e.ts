import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { AxeReport } from '../../support/axe.js';
import type { Ctx } from '../../support/flows-a.js';

// #87 §12 on the web mock at phone size (`?sheetLayouts=1&mock=mobile`, 390x844): the Sheet page has a "Layout & design"
// row instead of the desktop pickers and no Edit layout button. Its full-screen screen sets this character's design and
// art amount, the Classic switch and the app-wide layout ("Use this layout"), offers "Import layout file", and says
// layouts are made on a computer. Deterministic.

const PHONE = { width: 390, height: 844 } as const;
/** The app's touch target on phones (`--target`, styles/tokens.css; §15). */
const PHONE_TARGET_PX = 44;


async function openScreen(ctx: Ctx): Promise<void> {
  await ctx.browser.setViewport(PHONE);
  // Phones have no menu bar: a tile is selected with a tap and opened with its Open button.
  await ctx.app.open('/?sheetLayouts=1&mock=mobile#/characters');
  await ctx.screen.getByRole('button', /^Brannoc Ironvale, /).tap();
  await ctx.screen.getByRole('button', 'Open Brannoc Ironvale').tap();
  await expect(ctx.screen.getByRole('button', 'Open Brannoc Ironvale')).toBeHidden();
  await ctx.browser.evaluate((_: null) => { location.hash = '#/sheet'; return true; }, null);
  await ctx.screen.getByRole('button', /Layout & design/).tap();
  await expect(ctx.screen.getByRole('dialog', 'Layout & design')).toBeVisible();
}

describe('#87 phone Layout & design screen (web mock)', { tags: ['sheet-layouts'] }, () => {
  test('picks a layout for all characters and never offers editing', async (ctx) => {
    await ctx.browser.setViewport(PHONE);
    // Phones have no menu bar: a tile is selected with a tap and opened with its Open button.
    await ctx.app.open('/?sheetLayouts=1&mock=mobile#/characters');
    await ctx.screen.getByRole('button', /^Brannoc Ironvale, /).tap();
    await ctx.screen.getByRole('button', 'Open Brannoc Ironvale').tap();
    await expect(ctx.screen.getByRole('button', 'Open Brannoc Ironvale')).toBeHidden();
    await ctx.browser.evaluate((_: null) => { location.hash = '#/sheet'; return true; }, null);
    await expect(ctx.screen.getByRole('button', /Layout & design/)).toBeVisible();
    await expect(ctx.screen.getByRole('button', 'Edit layout')).toBeHidden();

    await ctx.screen.getByRole('button', /Layout & design/).tap();
    const dlg = ctx.screen.getByRole('dialog', 'Layout & design');
    await expect(dlg).toBeVisible();
    await expect(dlg.getByText(/Create and edit layouts on a computer/)).toBeVisible();
    await expect(dlg.getByRole('slider', 'Art amount')).toBeVisible();
    await expect(dlg.getByRole('button', 'Import layout file')).toBeVisible();

    const cards = dlg.getByRole('radiogroup', 'Layouts');
    await expect(cards.getByRole('radio', /^Borealis.*In use/)).toBeVisible();
    await cards.getByRole('radio', /^Compact/).tap();
    await dlg.getByRole('button', 'Use this layout').tap();
    await expect(cards.getByRole('radio', /^Compact.*In use/)).toBeVisible();

    await dlg.getByRole('switch', 'Classic sheet (all characters)').tap();
    await expect(dlg.getByText('Classic: black and white')).toBeVisible();
    await dlg.getByRole('button', 'Close').last().tap();
    await expect(dlg).toBeHidden();
  });

  test('every control is a full touch target, and axe finds nothing critical or serious', async (ctx) => {
    await openScreen(ctx);
    await expect(ctx.screen.getByRole('dialog', 'Layout & design').getByRole('slider', 'Art amount')).toBeVisible();
    const small = await ctx.browser.evaluate((min: number) => {
      const dlg = [...document.querySelectorAll<HTMLElement>('[role="dialog"]')].find((d) => d.textContent?.includes('Layout for all characters'));
      const controls = [...(dlg?.querySelectorAll<HTMLElement>('button, select, input:not([type="file"]), [role="switch"], [role="radio"]') ?? [])];
      return controls
        .filter((c) => c.offsetParent !== null)
        .map((c) => ({ name: c.getAttribute('aria-label') ?? c.textContent?.trim().slice(0, 30) ?? c.tagName, h: Math.round(c.getBoundingClientRect().height) }))
        .filter((c) => c.h < min);
    }, PHONE_TARGET_PX);
    if (small.length) throw new Error(`controls under ${PHONE_TARGET_PX} px: ${JSON.stringify(small)}`);
    const axe = new AxeReport();
    await axe.check(ctx, 'phone Layout & design');
    axe.assertClean();
  });
});
