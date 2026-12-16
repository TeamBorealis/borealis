// @vitest-environment node
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { devices, webkit, type Browser, type BrowserContextOptions } from "playwright";
import { framePreviewHtml } from "../pages/sheet/previewFrame";

// #104 (Xelial): in the iOS app the sheet preview's text overlapped and was squashed, while the saved PDF was fine. The
// preview shrank the page with CSS `zoom`, and WebKit before iOS 27 keeps text of 9 px or more from going below 9 px under
// `zoom` (Safari 18: body text drawn at 9 px instead of 4.5 px in boxes that did shrink). Current WebKit does not clamp,
// but it still lays the zoomed text out at its tiny size, with other line breaks than the page has at print size. The
// preview must draw the printed page scaled as a whole, like the PDF: in WebKit at phone width every text box sits where
// the same preview at desktop width puts it, relative to the page.
// Since 1.6 (#87) the preview is the PDF's own pages (an SVG per page from the block composer); the samples are the
// composed renderer's fixtures, and the text measured is the SVG's.
// Needs Playwright's WebKit (`npx playwright install webkit`; CI installs it before the UI tests).

const FIXTURES = resolve(__dirname, "../../../e2e/fixtures/sheet-composed");
const SAMPLES = ["borealis-2014-letter.html", "borealis-2024-a4.html"];
/** Largest allowed difference of a text box (position or size), in page widths: under a CSS pixel at print size. */
const TOLERANCE = 0.001;
const HOST = '<!doctype html><meta name="viewport" content="width=device-width, initial-scale=1">'
  + "<style>html{-webkit-text-size-adjust:100%}body{margin:0}iframe{display:block;border:0;width:100vw;height:100vh}</style><iframe></iframe>";
/** Desktop reference at a phone's pixel density, so device-pixel snapping is the same. */
const desktop = (deviceScaleFactor: number | undefined): BrowserContextOptions => ({ viewport: { width: 1024, height: 900 }, deviceScaleFactor });
const PHONES = ["iPhone 15", "iPhone SE"] as const;

interface TextBox { text: string; x: number; y: number; w: number; h: number }

let browser: Browser;
beforeAll(async () => { browser = await webkit.launch(); });
afterAll(async () => { await browser?.close(); });

/** Text boxes of page 1 of `html` framed as the app frames it, relative to the page's drawn width. */
async function textBoxes(html: string, options: BrowserContextOptions): Promise<TextBox[]> {
  const context = await browser.newContext(options);
  try {
    const page = await context.newPage();
    await page.setContent(HOST);
    await page.evaluate((doc) => new Promise<void>((done) => {
      const frame = document.querySelector("iframe") as HTMLIFrameElement;
      frame.onload = () => done();
      frame.srcdoc = doc;
    }), framePreviewHtml(html));
    return await page.evaluate(() => {
      const doc = (document.querySelector("iframe") as HTMLIFrameElement).contentDocument as Document;
      const sheet = doc.querySelector(".page") as Element;
      const p = sheet.getBoundingClientRect();
      const boxes: TextBox[] = [];
      const walk = doc.createTreeWalker(sheet, NodeFilter.SHOW_TEXT);
      for (let n = walk.nextNode(); n; n = walk.nextNode()) {
        const text = (n.textContent ?? "").trim();
        if (!text || n.parentElement?.closest(".sr")) continue;
        const range = doc.createRange();
        range.selectNodeContents(n);
        const b = range.getBoundingClientRect();
        if (b.width) boxes.push({ text: text.slice(0, 24), x: (b.left - p.left) / p.width, y: (b.top - p.top) / p.width, w: b.width / p.width, h: b.height / p.width });
      }
      return boxes;
    });
  } finally {
    await context.close();
  }
}

describe("#104 the sheet preview on a phone is the printed page scaled down", () => {
  it.each(SAMPLES)("%s: WebKit at phone width lays out every text box as at desktop width", async (file) => {
    const html = readFileSync(resolve(FIXTURES, file), "utf8");
    for (const phone of PHONES) {
      const reference = await textBoxes(html, desktop(devices[phone].deviceScaleFactor));
      expect(reference.length).toBeGreaterThan(100);
      const boxes = await textBoxes(html, devices[phone]);
      expect(boxes.map((b) => b.text), phone).toEqual(reference.map((b) => b.text));
      const moved = boxes.filter((b, i) => {
        const r = reference[i] as TextBox;
        return Math.max(Math.abs(b.x - r.x), Math.abs(b.y - r.y), Math.abs(b.w - r.w), Math.abs(b.h - r.h)) > TOLERANCE;
      });
      expect(moved.map((b) => b.text), `${phone}: text laid out differently from the printed page`).toEqual([]);
    }
  });
});
