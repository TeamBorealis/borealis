import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { expectEqual } from '../../support/index.js';
import { addBlock, type EditorCtx as Ctx, focusBlock, live, menu, openEditor } from '../../support/sheet-editor.js';

// #87 layout editor canvas (§11 redesign, §11.2, §11.3, §20) on the web mock at desktop size. The pages stack in the pane
// like the Sheet preview; the selected block carries a small bar. The web mock's engine (ui/src/api/mock/sheet-engine-mock.ts)
// draws frames only and estimates fit from comfortable sizes; a swap exchanges the two rectangles exactly. How the real
// engine adapts arrangements is tested in Rust (src-tauri/src/sheet_compose_tests.rs).
// The Borealis pages are packed edge to edge, so the move, resize and delete tests build their own page: a new page 6 with a
// Portrait (3 x 8) and a Companion (6 x 16) added with Add block at the first free spots, column 1 and column 4 of row 4.
// Pointer drags are sent as PointerEvents from the page so they do not depend on the runner's mouse API; a drag stays on
// the page it started on, and the helpers measure that page.

/** A new page 6 with a Portrait at column 1, row 4 (3 x 8) and a Companion at column 4, row 4 (6 x 16). */
async function portraitPage(ctx: Ctx): Promise<void> {
  await menu(ctx, 'Add a page');
  await expect(live(ctx)).toHaveText('Page 6 added.');
  await addBlock(ctx, 'Portrait');
  await expect(ctx.screen.getByRole('group', /^Portrait, column 1, row 4, 3 by 8 cells/)).toBeVisible();
  await addBlock(ctx, 'Companion');
  await expect(ctx.screen.getByRole('group', /^Companion, column 4, row 4, 6 by 16 cells/)).toBeVisible();
}

/** Press on a block (or one of its resize handles) at a cell, in page cells. The block's page is kept for the moves. */
async function pointerDown(ctx: Ctx, label: string, cell: [number, number], handle: string | null = null): Promise<void> {
  await ctx.browser.evaluate(({ label, cell, handle }: { label: string; cell: [number, number]; handle: string | null }) => {
    const blk = [...document.querySelectorAll<HTMLElement>('.le-blk')].find((b) => (b.getAttribute('aria-label') ?? '').startsWith(label))!;
    blk.scrollIntoView({ block: 'center' });
    const page = blk.closest<HTMLElement>('.le-page')!;
    (window as unknown as { __lePage: HTMLElement }).__lePage = page;
    const r = page.getBoundingClientRect();
    const a4 = page.dataset.paper === 'a4';
    const [w, h, right, bottom] = a4 ? [595, 842, 553, 794] : [612, 792, 570, 736];
    const cp = (right - 42 + 6) / 12;
    const rp = (bottom - 40) / 58;
    const target = handle ? blk.querySelector<HTMLElement>(`[data-h="${handle}"]`)! : blk;
    const hr = target.getBoundingClientRect();
    const x = handle ? hr.left + hr.width / 2 : r.left + ((42 + (cell[0] + 0.5) * cp) / w) * r.width;
    const y = handle ? hr.top + hr.height / 2 : r.top + ((40 + (cell[1] + 0.5) * rp) / h) * r.height;
    target.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true, button: 0, pointerId: 1, clientX: x, clientY: y }));
    return true;
  }, { label, cell, handle });
}

/** Move the pointer to a cell of the page the drag started on (or the last page), or over the editor's left column. */
async function pointerMove(ctx: Ctx, to: [number, number] | 'column'): Promise<void> {
  await ctx.browser.evaluate((to: [number, number] | 'column') => {
    let x: number;
    let y: number;
    if (to === 'column') {
      const p = document.querySelector<HTMLElement>('aside[aria-label="Layout editor"]')!.getBoundingClientRect();
      x = p.left + p.width / 2;
      y = p.top + p.height - 80;
    } else {
      const pages = document.querySelectorAll<HTMLElement>('.le-sheet[data-kind="designed"] .le-page');
      const page = (window as unknown as { __lePage?: HTMLElement }).__lePage ?? pages[pages.length - 1]!;
      const r = page.getBoundingClientRect();
      const a4 = page.dataset.paper === 'a4';
      const [w, h, right, bottom] = a4 ? [595, 842, 553, 794] : [612, 792, 570, 736];
      x = r.left + ((42 + (to[0] + 0.5) * ((right - 42 + 6) / 12)) / w) * r.width;
      y = r.top + ((40 + (to[1] + 0.5) * ((bottom - 40) / 58)) / h) * r.height;
    }
    window.dispatchEvent(new PointerEvent('pointermove', { bubbles: true, pointerId: 1, clientX: x, clientY: y }));
    return true;
  }, to);
}

async function pointerUp(ctx: Ctx): Promise<void> {
  await ctx.browser.evaluate((_: null) => {
    window.dispatchEvent(new PointerEvent('pointerup', { bubbles: true, pointerId: 1 }));
    delete (window as unknown as { __lePage?: HTMLElement }).__lePage;
    return true;
  }, null);
}

/** The label of the ghost of a tone, once it is drawn (up to 2 s; '' when none). */
async function ghostText(ctx: Ctx, tone: string): Promise<string> {
  for (let i = 0; i < 20; i++) {
    const t = await ctx.browser.evaluate((x: string) => document.querySelector(`.le-ghost[data-ghost="${x}"] .le-glb`)?.textContent ?? '', tone);
    if (t) return t;
    await new Promise((r) => setTimeout(r, 100));
  }
  return '';
}

describe('#87 layout editor canvas (web mock)', { tags: ['sheet-layouts'] }, () => {
  test('stacks the pages with a numbered rail; the rail scrolls a page into view', async (ctx) => {
    await openEditor(ctx);
    const rail = ctx.screen.getByRole('navigation', 'Pages');
    await expect(rail.getByRole('button', 'Page 1')).toHaveAttribute('aria-current', 'page');
    const pages = await ctx.browser.evaluate((_: null) => document.querySelectorAll('.le-sheet').length, null);
    expectEqual('every page is stacked', '5', String(pages));
    await rail.getByRole('button', 'Page 4').tap();
    await expect(rail.getByRole('button', 'Page 4')).toHaveAttribute('aria-current', 'page');
    await expect(ctx.browser.locator('.le-status')).toHaveText(/^Prints \d+ /);
  });

  test('adds a block with Add block and Enter, and by dragging it from the list onto a new page', async (ctx) => {
    await openEditor(ctx);
    await menu(ctx, 'Add a page');
    await expect(live(ctx)).toHaveText('Page 6 added.');
    await addBlock(ctx, 'Spell list');
    await expect(ctx.screen.getByRole('group', /^Spell list, column 1, row 4, 8 by 13 cells/)).toBeVisible();
    // Drag a Companion from the Add block list to column 1, row 20 of page 6.
    await ctx.screen.getByRole('button', 'Add block').tap();
    await ctx.screen.getByLabel('Search blocks').fill('Companion');
    await ctx.browser.evaluate((_: null) => {
      const o = document.querySelector<HTMLElement>('.le-opt[data-kind="companion"]')!;
      const b = o.getBoundingClientRect();
      o.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true, button: 0, clientX: b.left + 5, clientY: b.top + 5 }));
      return true;
    }, null);
    await pointerMove(ctx, [0, 19]);
    await expect(ctx.browser.locator('.le-chip')).toBeVisible();
    await pointerUp(ctx);
    await expect(ctx.screen.getByRole('group', /^Companion, column 1, row 20, 6 by 16 cells/)).toBeVisible();
  });

  test('moves a block by dragging; the ghost outline is the only guide and no grid is drawn', async (ctx) => {
    await openEditor(ctx);
    await portraitPage(ctx);
    const grid = await ctx.browser.evaluate((_: null) => {
      const lined = [...document.querySelectorAll<HTMLElement>('.le-page')].some((p) => getComputedStyle(p).backgroundImage !== 'none' || p.querySelector('[class*="grid"]'));
      return lined ? 'drawn' : 'none';
    }, null);
    expectEqual('no grid on the pages', 'none', grid);
    await pointerDown(ctx, 'Portrait', [1, 10]);
    await pointerMove(ctx, [1, 37]);
    expectEqual('the ghost shows the size', '3 × 8', await ghostText(ctx, 'ok'));
    await pointerUp(ctx);
    await expect(ctx.screen.getByRole('group', /^Portrait, column 1, row 31, 3 by 8 cells/)).toBeVisible();
  });

  test('resizes from the bottom handle; a resize into another block is refused', async (ctx) => {
    await openEditor(ctx);
    await portraitPage(ctx);
    await ctx.screen.getByRole('group', /^Portrait,/).tap();
    await pointerDown(ctx, 'Portrait', [0, 0], 's');
    await pointerMove(ctx, [1, 22]);
    await pointerUp(ctx);
    await expect(ctx.screen.getByRole('group', /^Portrait, column 1, row 4, 3 by 20 cells/)).toBeVisible();
    await pointerDown(ctx, 'Portrait', [0, 0], 'e');
    await pointerMove(ctx, [6, 12]);
    expectEqual('the refused resize names the block in the way', 'Overlaps Companion', await ghostText(ctx, 'bad'));
    await pointerUp(ctx);
    await expect(ctx.screen.getByRole('group', /^Portrait, column 1, row 4, 3 by 20 cells/)).toBeVisible();
  });

  test('swaps two blocks of the same size when the pointer is over the other one', async (ctx) => {
    await openEditor(ctx);
    await pointerDown(ctx, 'Personality', [5, 54]);
    await pointerMove(ctx, [9, 54]);
    await expect(ctx.browser.locator('.le-ghost[data-ghost="swap"]')).toBeVisible();
    await expect(ctx.browser.locator('.le-ghost[data-ghost="swap2"]')).toBeVisible();
    await expect(ctx.browser.locator('.le-ghost[data-ghost="swap"] .le-glb')).toHaveText(/^⇄ Personality: /);
    await expect(ctx.browser.locator('.le-ghost[data-ghost="swap2"] .le-glb')).toHaveText(/^Equipment: /);
    await pointerUp(ctx);
    await expect(ctx.screen.getByRole('group', /^Personality, column 9, row 53, 4 by 6 cells/)).toBeVisible();
    await expect(ctx.screen.getByRole('group', /^Equipment, column 5, row 53, 4 by 6 cells/)).toBeVisible();
    await expect(ctx.screen.getByTestId('le-toast')).toHaveText(/^Swapped Personality \(.+\) and Equipment \(.+\)\.\s*Undo/);
  });

  test('swaps into a smaller place: the rectangles are exchanged exactly, with an Undo toast', async (ctx) => {
    await openEditor(ctx);
    await pointerDown(ctx, 'Vitals', [6, 7]);
    await pointerMove(ctx, [6, 12]);
    await pointerUp(ctx);
    await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 13, 8 by 3 cells/)).toBeVisible();
    await expect(ctx.screen.getByRole('group', /^Combat stats, column 5, row 6, 8 by 7 cells/)).toBeVisible();
    const toast = ctx.screen.getByTestId('le-toast');
    // Each side says how it fits in its new place (the engine's badge text, §11.2.4).
    await expect(toast).toHaveText(/^Swapped Vitals \(.*fits\) and Combat stats \(.*fits\)\./);
    await toast.getByRole('button', 'Undo').tap();
    await expect(ctx.screen.getByRole('group', /^Vitals, column 5, row 6, 8 by 7 cells/)).toBeVisible();
  });

  test('refuses a partial overlap with a hatched ghost that names the block', async (ctx) => {
    await openEditor(ctx);
    await portraitPage(ctx);
    await pointerDown(ctx, 'Portrait', [1, 10]);
    await pointerMove(ctx, [2, 25]);
    expectEqual('refused ghost label', 'Overlaps Companion (point at it to swap)', await ghostText(ctx, 'bad'));
    await pointerUp(ctx);
    await expect(ctx.screen.getByTestId('le-toast')).toHaveText(/^Cannot move: overlaps Companion\. Point at it to swap\./);
    await expect(ctx.screen.getByRole('group', /^Portrait, column 1, row 4, 3 by 8 cells/)).toBeVisible();
  });

  test("deletes with the bar's bin, by dragging to the left column and by key; each can be undone", async (ctx) => {
    await openEditor(ctx);
    await portraitPage(ctx);
    await ctx.screen.getByRole('group', /^Portrait,/).tap();
    await ctx.screen.getByRole('toolbar', 'Portrait').getByRole('button', 'Remove Portrait').tap();
    await expect(ctx.screen.getByRole('group', /^Portrait,/)).toBeHidden();
    await expect(ctx.screen.getByTestId('le-toast')).toHaveText(/^Removed Portrait\./);
    await ctx.screen.getByTestId('le-toast').getByRole('button', 'Undo').tap();
    await expect(ctx.screen.getByRole('group', /^Portrait,/)).toBeVisible();

    await pointerDown(ctx, 'Companion, column 4, row 4', [6, 8]);
    await pointerMove(ctx, 'column');
    await expect(ctx.screen.getByText('Drop here to remove Companion')).toBeVisible();
    await pointerUp(ctx);
    await expect(ctx.screen.getByRole('group', /^Companion, column 4, row 4/)).toBeHidden();
    await ctx.browser.keyboard.press('Control+z');
    await expect(ctx.screen.getByRole('group', /^Companion, column 4, row 4/)).toBeVisible();

    await focusBlock(ctx, 'Portrait');
    await ctx.browser.keyboard.press('Delete');
    await expect(live(ctx)).toHaveText('Portrait removed. Ctrl+Z to undo.');
  });

  test("the block's bar: More changes the frame, the arrangement list picks another arrangement", async (ctx) => {
    await openEditor(ctx);
    await ctx.screen.getByRole('group', /^Skills,/).tap();
    const bar = ctx.screen.getByRole('toolbar', 'Skills');
    await bar.getByRole('button', 'More options for Skills').tap();
    const more = ctx.screen.getByRole('group', 'More options for Skills');
    await expect(more).toBeVisible();
    await more.getByRole('button', 'Card').tap();
    await expect(more.getByRole('button', 'Card')).toHaveAttribute('aria-pressed', 'true');
    await ctx.browser.keyboard.press('Escape');
    await expect(more).toBeHidden();
    await bar.getByRole('button', /^Arrangement: /).tap();
    await ctx.screen.getByRole('menu', 'Arrangement').getByRole('menuitemradio', /^2 columns/).tap();
    await expect(live(ctx)).toHaveText('Arrangement: 2 columns.');
  });

  test('More opened from a block at the foot of the page stays in the window; its frame tiles are the boxes they draw', async (ctx) => {
    await openEditor(ctx);
    // Equipment ends on the last row of page 1 (the sheet-layouts tutorial opened More from Attacks there).
    await ctx.screen.getByRole('group', /^Equipment, column 9, row 53/).tap();
    const bar = ctx.screen.getByRole('toolbar', 'Equipment');
    await bar.getByRole('button', 'More options for Equipment').tap();
    const more = ctx.screen.getByRole('group', 'More options for Equipment');
    await expect(more).toBeVisible();
    let box = '';
    for (let i = 0; i < 30; i++) {
      box = await ctx.browser.evaluate((_: null) => {
        const p = document.querySelector<HTMLElement>('.le-more')!;
        const r = p.getBoundingClientRect();
        const inside = r.top >= 0 && r.bottom <= window.innerHeight && r.right <= window.innerWidth;
        // Whatever does not fit scrolls inside: the last row ("When empty") is reachable.
        const reachable = p.scrollHeight <= p.clientHeight + 1 || getComputedStyle(p).overflowY === 'auto';
        return inside && reachable ? 'inside' : `${Math.round(r.top)}..${Math.round(r.bottom)} of ${window.innerHeight}`;
      }, null);
      if (box === 'inside') break;
      await new Promise((r) => setTimeout(r, 100));
    }
    expectEqual('More stays inside the window', 'inside', box);
    await expect(more.getByRole('group', 'When empty')).toBeVisible();
    const tiles = await ctx.browser.evaluate((_: null) => {
      const out: string[] = [];
      for (const t of document.querySelectorAll<HTMLElement>('.le-more .le-tile')) {
        t.scrollIntoView({ block: 'nearest' });
        const r = t.getBoundingClientRect();
        const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
        const ok = r.height >= 30 && r.height <= 60 && r.width <= 60 && !!hit && t.contains(hit);
        if (!ok) out.push(`${t.textContent}: ${Math.round(r.width)} x ${Math.round(r.height)}, centre hits ${hit?.className ?? 'nothing'}`);
      }
      return out.join('; ');
    }, null);
    expectEqual('every frame tile is the box it draws, and its centre is on it', '', tiles);
    await more.getByRole('button', 'Card').tap();
    await expect(more.getByRole('button', 'Card')).toHaveAttribute('aria-pressed', 'true');
    // B-240: moved to fit, More once covered its own bar; its toggle stays in sight and closes it.
    const covered = await ctx.browser.evaluate((_: null) => {
      const t = document.querySelector<HTMLElement>('.le-bar button[aria-label^="More options for"]')!;
      const r = t.getBoundingClientRect();
      const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
      return hit && t.contains(hit) ? '' : `the toggle's centre shows ${hit?.className || hit?.tagName || 'nothing'}`;
    }, null);
    expectEqual('the More toggle is not covered by More', '', covered);
    await bar.getByRole('button', 'More options for Equipment').tap();
    await expect(more).toBeHidden();
  });

  test('More closes on a click outside the bar, and on Esc while the focus is not in the bar (B-240)', async (ctx) => {
    await openEditor(ctx);
    await ctx.screen.getByRole('group', /^Skills,/).tap();
    const bar = ctx.screen.getByRole('toolbar', 'Skills');
    const more = ctx.screen.getByRole('group', 'More options for Skills');
    await bar.getByRole('button', 'More options for Skills').tap();
    await expect(more).toBeVisible();
    await ctx.screen.getByRole('heading', 'Edit layout').tap();
    await expect(more).toBeHidden();
    await expect(bar).toBeVisible();

    await bar.getByRole('button', 'More options for Skills').tap();
    await expect(more).toBeVisible();
    await ctx.browser.evaluate((_: null) => { (document.activeElement as HTMLElement | null)?.blur(); return document.activeElement === document.body; }, null);
    await ctx.browser.keyboard.press('Escape');
    await expect(more).toBeHidden();
    await expect(bar).toBeVisible();
  });

  test('More stays clear of the page rail and is drawn over everything under it', async (ctx) => {
    // The sheet-layouts tutorial (run 5) opened More from Attacks in the bottom-right slot of page 1: the panel ran under
    // the page rail, whose numbers and thumbnails cut off its sizes, Shrink to fit and Hide. Every block at the foot of
    // page 1 is tried.
    await openEditor(ctx);
    for (const name of ['Personality', 'Equipment']) {
      await ctx.screen.getByRole('group', new RegExp(`^${name}, column \\d+, row 53`)).tap();
      const bar = ctx.screen.getByRole('toolbar', name);
      await bar.getByRole('button', `More options for ${name}`).tap();
      await expect(ctx.screen.getByRole('group', `More options for ${name}`)).toBeVisible();
      let found = '';
      for (let i = 0; i < 30; i++) {
        found = await ctx.browser.evaluate((_: null) => {
          const panel = document.querySelector<HTMLElement>('.le-more')!;
          const p = panel.getBoundingClientRect();
          const rail = document.querySelector<HTMLElement>('.le-rail')!.getBoundingClientRect();
          const bad: string[] = [];
          if (p.left < rail.right && rail.left < p.right && p.top < rail.bottom && rail.top < p.bottom) {
            bad.push(`panel ${Math.round(p.left)}..${Math.round(p.right)} over the rail ${Math.round(rail.left)}..${Math.round(rail.right)}`);
          }
          // Every point of the panel shows the panel: nothing is drawn over it.
          for (let x = p.left + 2; x < p.right - 1; x += 12) {
            for (let y = p.top + 2; y < p.bottom - 1; y += 12) {
              const hit = document.elementFromPoint(x, y);
              if (!hit || !panel.contains(hit)) { bad.push(`(${Math.round(x)}, ${Math.round(y)}) shows ${hit?.className || hit?.tagName || 'nothing'}`); break; }
            }
            if (bad.length > 3) break;
          }
          return bad.join('; ');
        }, null);
        if (found === '') break;
        await new Promise((r) => setTimeout(r, 100));
      }
      expectEqual(`More for ${name}: clear of the rail and on top`, '', found);
      await ctx.browser.keyboard.press('Escape');
    }
  });

  test('Compact: a block whose edge moved is outlined where it printed, not at its cells (§7 rule 12)', async (ctx) => {
    await openEditor(ctx);
    await ctx.screen.getByRole('button', /^Layout \(all characters\)/).tap();
    await ctx.screen.getByRole('option', /^Compact/).tap();
    await expect(live(ctx)).toHaveText('Every character\'s sheet now uses "Compact (one page)".');
    // The spell column is designed 23 rows tall (rows 26-48); the mock's flexible edge gives 4 of them to the features
    // block under it, so its outline is 19 rows tall. Rows measured on the page as drawn: (height + gutter) / row pitch.
    let rows = '';
    for (let i = 0; i < 30 && rows !== '19'; i++) {
      rows = await ctx.browser.evaluate((_: null) => {
        const blk = [...document.querySelectorAll<HTMLElement>('.le-blk')].find((b) => /column 9, row 26, 4 by 23 cells/.test(b.getAttribute('aria-label') ?? ''));
        if (!blk) return '';
        const page = blk.closest<HTMLElement>('.le-page')!;
        const a4 = page.dataset.paper === 'a4';
        const [h, bottom] = a4 ? [842, 794] : [792, 736];
        const pt = (blk.getBoundingClientRect().height / page.getBoundingClientRect().height) * h;
        return String(Math.round((pt + 6) / ((bottom - 40) / 58)));
      }, null);
      if (rows !== '19') await new Promise((r) => setTimeout(r, 100));
    }
    expectEqual('the spell column is outlined at its printed 19 rows', '19', rows);
  });
});
