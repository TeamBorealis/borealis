import { describe, expect, it } from "vitest";
import { framePreviewHtml, PREVIEW_CSS } from "../pages/sheet/previewFrame";
import { parseRules } from "./cssRules";

// B-145 (tester eylonke, 2026-11-02): in a phone-wide preview the sheet page was laid out narrower than its paper, so the
// HP, hit dice and death saves boxes overlapped and Size and Speed were cut. The preview must keep the page at its
// printed width (612 pt Letter, 595 pt A4) and scale the whole page to the frame instead.

const LETTER = '<html><head></head><body class="sheet"><div class="desk"><section class="page letter" data-page="character"></section></div></body></html>';
const A4 = LETTER.replace("page letter", "page a4");
/** Printed page widths in CSS px (1 pt = 4/3 px). */
const PAGE_PX = { letter: 612 * (4 / 3), a4: 595 * (4 / 3) };
/** The classic scrollbar the preview reserves. */
const SCROLLBAR = 17;
const WIDTHS = [320, 360, 376, 392, 440, 600, 744, 1024, 1600];

const styleOf = (html: string): string => html.slice(html.indexOf("<style>") + 7, html.indexOf("</style>"));

/** The `.desk` scale the frame's CSS gives at a viewport `width` (the last matching rule wins). */
function scaleAt(css: string, width: number): number {
  let scale = 1;
  for (const r of parseRules(css)) {
    if (!r.selectors.some((s) => /\.desk$/.test(s))) continue;
    const m = /transform:\s*scale\(([\d.]+)\)/.exec(r.body);
    if (!m) continue;
    const min = r.atRules.map((a) => /min-width:\s*(\d+)px/.exec(a)).find(Boolean);
    const max = r.atRules.map((a) => /max-width:\s*(\d+)px/.exec(a)).find(Boolean);
    if (min && width < Number(min[1])) continue;
    if (max && width > Number(max[1])) continue;
    scale = Number(m[1]);
  }
  return scale;
}

describe("B-145 sheet preview keeps the printed page and scales it", () => {
  it("never overrides a page's width or height", () => {
    for (const r of parseRules(PREVIEW_CSS)) {
      if (!r.selectors.some((s) => /\.(page|letter|a4)\b/.test(s))) continue;
      expect(r.body, r.selectors.join(",")).not.toMatch(/(^|;)\s*(width|max-width|min-height|height)\s*:/);
    }
  });

  it.each(WIDTHS)("fits a Letter page into a %i px frame without reflowing it", (width) => {
    const scale = scaleAt(styleOf(framePreviewHtml(LETTER)), width);
    const drawn = PAGE_PX.letter * scale;
    expect(drawn).toBeLessThanOrEqual(width - SCROLLBAR);
    // and uses the frame: at most one 10 px step narrower than the room it has
    expect(drawn).toBeGreaterThan(width - SCROLLBAR - 12);
  });

  it.each(WIDTHS)("fits an A4 page into a %i px frame by its own width", (width) => {
    const scale = scaleAt(styleOf(framePreviewHtml(A4)), width);
    const drawn = PAGE_PX.a4 * scale;
    expect(drawn).toBeLessThanOrEqual(width - SCROLLBAR);
    expect(drawn).toBeGreaterThan(width - SCROLLBAR - 12);
  });

  it("overrides the renderer's fixed phone zoom", () => {
    // The renderer's own `@media(max-width:700px){.desk{zoom:.55}}` must lose to the preview's rules, which reset it.
    const rules = parseRules(styleOf(framePreviewHtml(LETTER))).filter((r) => r.selectors.includes("body.sheet .desk"));
    expect(rules.length).toBeGreaterThan(10);
    expect(rules.find((r) => r.atRules.length === 0)?.body).toMatch(/(^|;)\s*zoom:\s*1\s*(;|$)/);
  });

  // #104 (Xelial): on iOS the preview's text overlapped and was squashed. WebKit before iOS 27 keeps text of 9 px or
  // more from shrinking below 9 px under CSS `zoom`, so the zoomed-down page drew its text about twice too large. The
  // preview scales with a transform, which never changes a font size, and no rule shrinks the sheet with `zoom`.
  it("scales the sheet with a transform, never with CSS zoom", () => {
    for (const html of [LETTER, A4]) {
      for (const r of parseRules(styleOf(framePreviewHtml(html)))) {
        const zoom = /(^|;)\s*zoom:\s*([\d.]+)/.exec(r.body);
        if (zoom) expect(Number(zoom[2]), r.selectors.join(",")).toBe(1);
      }
    }
  });
});

// B-95: on the iPad 13" in portrait the preview was wider than its pane, cut off on the right, with labels overlapping.
// The desktop two-pane layout gives the preview frame 414 px at a 1024 px window and 422 px at 1032 px (the iPad 13"
// portrait width), measured in Chromium and WebKit. The page must scale down whole to that frame, as on a phone.
describe("B-95 sheet preview fits the iPad portrait pane", () => {
  const IPAD_PORTRAIT_FRAMES = [414, 422];

  it.each(IPAD_PORTRAIT_FRAMES)("scales Letter and A4 pages to a %i px frame, every page by the same factor", (width) => {
    for (const [html, paper] of [[LETTER, "letter"], [A4, "a4"]] as const) {
      const css = styleOf(framePreviewHtml(html));
      const scale = scaleAt(css, width);
      expect(scale).toBeLessThan(1);
      expect(PAGE_PX[paper] * scale).toBeLessThanOrEqual(width - SCROLLBAR);
      expect(PAGE_PX[paper] * scale).toBeGreaterThan(width - SCROLLBAR - 12);
      // One uniform scale on the whole desk (width and height together), laid out exactly as wide as the paper, never
      // narrower: the paper shape is kept.
      for (const r of parseRules(css).filter((x) => x.selectors.some((s) => /\.desk$/.test(s)))) {
        expect(r.body).not.toMatch(/(^|;)\s*(max-width|height)\s*:/);
        expect(r.body).not.toMatch(/scale\([^)]*,/);
        const w = /(^|;)\s*width:\s*([\d.]+)px/.exec(r.body);
        if (w) expect(Number(w[2])).toBeCloseTo(PAGE_PX[paper], 6);
      }
    }
  });

  it("keeps iOS from enlarging the scaled-down text inside the frame, as the app does for itself", () => {
    const html = parseRules(PREVIEW_CSS).find((r) => r.selectors.includes("html") && r.atRules.length === 0)!;
    expect(html.body).toMatch(/-webkit-text-size-adjust:\s*100%/);
    expect(html.body).toMatch(/(^|;)\s*text-size-adjust:\s*100%/);
  });
});
