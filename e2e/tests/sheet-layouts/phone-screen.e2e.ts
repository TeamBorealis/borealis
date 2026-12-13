import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { AxeReport } from '../../support/axe.js';
import type { Ctx } from '../../support/flows-a.js';

// #87 §12 on the web mock at phone size (`?sheetLayouts=1&mock=mobile`, 390x844): the Sheet page has a "Layout & design"
// row instead of the desktop pickers and no Edit layout button. Its full-screen screen sets this character's design and
// art amount, the Classic switch and the app-wide layout ("Use this layout"), offers "Import layout file" and "Share
// layout", and says layouts are made on a computer. Deterministic.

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
    await expect(dlg.getByRole('button', 'Share layout')).toBeVisible();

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

  test('the row and the screen read in the light and dark themes, and Art amount is said once', async (ctx) => {
    await openScreen(ctx);
    await expect(ctx.screen.getByRole('dialog', 'Layout & design').getByRole('slider', 'Art amount')).toBeVisible();
    for (const theme of ['light', 'dark'] as const) {
      const low = await ctx.browser.evaluate((t: string) => {
        document.documentElement.setAttribute('data-theme', t);
        const rgb = (c: string): number[] => (c.match(/[\d.]+/g) ?? []).map(Number);
        const lum = ([r, g, b]: number[]) => [r!, g!, b!].map((v) => v / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
          .reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i]!, 0);
        /** The colour behind an element: its backgrounds from the page up, alpha blended. */
        const behind = (el: Element): number[] => {
          const layers: number[][] = [];
          for (let e: Element | null = el; e; e = e.parentElement) {
            const c = rgb(getComputedStyle(e).backgroundColor);
            const a = c.length > 3 ? c[3]! : 1;
            if (a > 0) layers.push([c[0]!, c[1]!, c[2]!, a]);
            if (a >= 1) break;
          }
          return layers.reverse().reduce((acc, [r, g, b, a]) => [acc[0]! * (1 - a!) + r! * a!, acc[1]! * (1 - a!) + g! * a!, acc[2]! * (1 - a!) + b! * a!], [255, 255, 255]);
        };
        const texts = [...document.querySelectorAll<HTMLElement>('.v4-sheet-row, .v4-sheet-row small, .sl-phone-sec, .sl-phone-card b, .sl-phone-card small, .sl-phone .sl-hint')];
        return texts.filter((e) => e.offsetParent !== null && e.textContent?.trim()).map((e) => {
          const [hi, lo] = [lum(rgb(getComputedStyle(e).color)), lum(behind(e))].sort((x, y) => y - x);
          return { text: e.textContent!.trim().slice(0, 30), ratio: Math.round(((hi! + 0.05) / (lo! + 0.05)) * 10) / 10 };
        }).filter((x) => x.ratio < 4.5);
      }, theme);
      if (low.length) throw new Error(`${theme} theme: text under 4.5:1 ${JSON.stringify(low)}`);
    }
    const shown = await ctx.browser.evaluate((_: null) => [...document.querySelectorAll<HTMLElement>('[role="dialog"] *')]
      .filter((e) => e.children.length === 0 && e.textContent?.trim() === 'Art amount' && e.offsetWidth > 1).length, null);
    if (shown !== 1) throw new Error(`"Art amount" is shown ${shown} times`);
  });
});
