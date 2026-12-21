import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { type EditorCtx as Ctx, openEditor } from '../../support/sheet-editor.js';

// B-241 (1.6 real-app check): at Fit the editor showed a horizontal scrollbar in a window about 1100 px wide or less.
// Fit stopped at the smallest zoom step (30%), wider than the pane once the editor's column took its share; Fit now
// always fits (zoom.ts FIT_MIN). Measured in Chromium at the widths around it.
type Found = { client: number; scroll: number; wide: string[] };

/** Runs in the page: the pane's widths and every element that reaches past its content box. */
function measure(_: null): Found {
  const scroller = document.querySelector<HTMLElement>('.le-scroll')!;
  const box = scroller.getBoundingClientRect();
  const right = box.left + scroller.clientLeft + scroller.clientWidth;
  const wide: string[] = [];
  for (const el of scroller.querySelectorAll<HTMLElement>('*')) {
    const r = el.getBoundingClientRect();
    if (r.width > 0 && r.right > right + 0.5) {
      wide.push(`${el.tagName.toLowerCase()}.${[...el.classList].join('.')} right ${Math.round(r.right)} > ${Math.round(right)} w ${Math.round(r.width)}`);
    }
  }
  return { client: scroller.clientWidth, scroll: scroller.scrollWidth, wide: wide.slice(0, 20) };
}

describe('B-241 layout editor at Fit', { tags: ['sheet-layouts', 'b241'] }, () => {
  for (const width of [1000, 1024, 1100, 1180, 1355]) {
    test(`no horizontal scrollbar at Fit in a ${width} px window`, async (ctx: Ctx) => {
      await ctx.browser.setViewport({ width, height: 800 });
      await openEditor(ctx);
      const found = (await ctx.browser.evaluate(measure, null)) as Found;
      expect({ width, found }).toEqual({ width, found: { ...found, scroll: found.client, wide: [] } });
    });
  }
});
