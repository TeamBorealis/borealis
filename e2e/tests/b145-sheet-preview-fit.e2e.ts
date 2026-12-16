import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { bootToHome } from '../support/index.js';

// B-145 (tester eylonke, 2026-11-02): in a phone-wide preview page 1 was laid out narrower than its paper, so the HP,
// hit dice and death saves boxes overlapped, Size read "Mediu" and Speed wrapped to "30 / ft". B-146 (same tester):
// pages of the preview ran longer than their paper.
// Since 1.6 (#87) the preview is the PDF's own pages: one `<section class="page …">` per page holding an SVG drawn by the
// block composer, so nothing inside a page can reflow. This loads the composed renderer's output (the fixtures of
// `ui/src/test/sheet-composed-parity.test.ts`: Borealis 2014 Letter, 2024 A4, Classic, Compact, Blank) through the
// app's own `framePreviewHtml` into frames from phone to desktop width, and checks in Chromium that every page keeps its
// paper shape and size, every page's picture fills its page, and no page is wider than the frame.
const here = dirname(fileURLToPath(import.meta.url));
const FIXTURE_DIR = join(here, '../fixtures/sheet-composed');
const RATIO = { letter: 792 / 612, a4: 842 / 595 } as const;
/** Phone (360, 376 = a 392 px phone's frame), iPad portrait pane (440), tablet (744) and desktop widths. */
const WIDTHS = [360, 376, 440, 744, 1024];

type Probe = { html: string; width: number };
type Found = { ratios: number[]; heights: number[]; problems: string[] };

/** The fixtures listed in the folder's index (`name pages`), with their paper. */
function fixtures(): { file: string; ratio: number; pages: number }[] {
  return readFileSync(join(FIXTURE_DIR, 'index.txt'), 'utf8')
    .split('\n')
    .filter((l) => l.trim())
    .map((l) => {
      const [name, pages] = l.trim().split(/\s+/);
      return { file: `${name}.html`, ratio: name.includes('-a4') ? RATIO.a4 : RATIO.letter, pages: Number(pages) };
    });
}

/** Runs in the page: frame the document with the app's preview CSS and measure its pages. */
async function probe({ html, width }: Probe): Promise<Found> {
  const url = '/src/pages/sheet/previewFrame.ts';
  const mod = (await import(/* @vite-ignore */ url)) as { framePreviewHtml: (h: string) => string };
  document.getElementById('b145-frame')?.remove();
  const frame = document.createElement('iframe');
  frame.id = 'b145-frame';
  frame.style.cssText = `position:fixed;left:0;top:0;width:${width}px;height:900px;border:0;z-index:99999`;
  await new Promise<void>((ok) => { frame.onload = () => ok(); frame.srcdoc = mod.framePreviewHtml(html); document.body.append(frame); });
  const doc = frame.contentDocument as Document;
  const problems: string[] = [];
  const pages = [...doc.querySelectorAll('section.page')];
  const ratios = pages.map((p) => { const b = p.getBoundingClientRect(); return b.height / b.width; });
  const heights = pages.map((p) => p.getBoundingClientRect().height);
  pages.forEach((p, i) => {
    const b = p.getBoundingClientRect();
    if (b.right > doc.documentElement.clientWidth + 0.5) problems.push(`page ${i + 1} is wider than the ${width} px frame`);
    const svg = p.querySelector('svg');
    if (!svg) { problems.push(`page ${i + 1} has no picture`); return; }
    const s = svg.getBoundingClientRect();
    if (Math.abs(s.width - b.width) > 1 || Math.abs(s.height - b.height) > 1) problems.push(`page ${i + 1}: its picture is ${Math.round(s.width)}x${Math.round(s.height)} on a ${Math.round(b.width)}x${Math.round(b.height)} page`);
  });
  frame.remove();
  return { ratios, heights, problems };
}

describe('B-145 sheet preview fit', { tags: ['b145'] }, () => {
  test('every composed page keeps its paper shape and size, and its picture fills it, phone to desktop', async (ctx) => {
    await bootToHome(ctx);
    for (const { file, ratio, pages } of fixtures()) {
      const html = readFileSync(join(FIXTURE_DIR, file), 'utf8');
      for (const width of WIDTHS) {
        const found = (await ctx.browser.evaluate(probe, { html, width })) as Found;
        const at = `${file} at ${width} px`;
        expect({ at, problems: found.problems }).toEqual({ at, problems: [] });
        expect({ at, pages: found.ratios.length }).toEqual({ at, pages });
        for (const r of found.ratios) expect({ at, off: Math.abs(r - ratio) < 0.01 }).toEqual({ at, off: true });
        expect({ at, heights: new Set(found.heights.map(Math.round)).size }).toEqual({ at, heights: 1 });
      }
    }
  });
});
