import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { readFileSync } from "node:fs";
import { describe, expect, it, test } from "vitest";
import { MockApi } from "../../../api/mock";
import { renderApp, seededId } from "../../../test/utils";
import { framePageArt } from "../previewFrame";
import { CAT, blk, makeLayout, report } from "./__fixtures__/layout";
import { BlockMore } from "./BlockMore";
import { BlockView } from "./BlockView";
import { CHIP_MAX_W_PX, CHIP_MAX_W_PT } from "./chips";
import { CHIP_ROOM_PX, FIT_MIN, FIT_PAD_X, fitScale, paneFit, PX_PER_PT, RAIL_SPACE_PX, ZOOM_MIN } from "./zoom";

// #87 polish after the second showcase recording (spec §11 redesign): the page at Fit has no scrollbar of its own and is
// centred in the pane, hovering a block shows nothing, and Edit layout never flashes an empty page.

const EDITOR_LOAD_MS = 20_000;
/** A stylesheet's text (a variable path, so Vite leaves the URL alone). */
const css = (rel: string): string => readFileSync(new URL(rel, import.meta.url), "utf8");
const editorCss = css("./editor.css");
const sheetCss = css("../sheet.css");

/** The declarations of one exact selector in a stylesheet. */
function rule(css: string, selector: string): string {
  const at = css.indexOf(`${selector} {`);
  expect(at, selector).toBeGreaterThanOrEqual(0);
  return css.slice(at, css.indexOf("}", at));
}

describe("the page at Fit", () => {
  test("draws the engine's page flush with the paper, so it never scrolls inside the page", () => {
    const html = framePageArt("<html><head><style>.desk{padding:16px 0}</style></head><body class=\"sheet\"><div class=\"desk\"></div></body></html>");
    // The editor's rules come after the engine's (same specificity, so they win).
    expect(html.indexOf("overflow:hidden")).toBeGreaterThan(html.indexOf(".desk{padding:16px 0}"));
    expect(html).toContain("body.sheet .desk{padding:0}");
    expect(html).toContain("body.sheet .page{margin:0;box-shadow:none}");
    // The preview pane's iframe margin does not reach the page picture.
    expect(rule(editorCss, ".v4-sheet-pane.le-pane .le-page-art")).toMatch(/margin: 0;/);
  });

  test("is centred in the pane; the rail takes room on its side only while it shows", () => {
    const letter = { width: 612, height: 792 };
    expect(paneFit(900, 1400, letter, false)).toBe(fitScale(900, 1400, letter));
    expect(paneFit(900, 1400, letter, true)).toBe(fitScale(900 - RAIL_SPACE_PX, 1400, letter));
    expect(rule(editorCss, ".le-scroll")).toMatch(/scrollbar-gutter: stable both-edges;/);
    expect(rule(editorCss, ".le-pane.has-rail .le-scroll")).toMatch(new RegExp(`padding-right: ${20 + RAIL_SPACE_PX}px;`));
    // Each page keeps room on both sides for the ↪ chips just off the paper; Fit leaves it free.
    expect(rule(editorCss, ".le-sheet")).toMatch(new RegExp(`padding: 0 ${CHIP_ROOM_PX}px;`));
    expect(rule(editorCss, ".le-chip-cont")).toContain(`max-width: min(${CHIP_MAX_W_PT}pt, calc(${CHIP_MAX_W_PX} * var(--le-cu)));`);
    const narrow = fitScale(700, 4000, letter);
    expect(narrow * 612 * PX_PER_PT).toBeLessThanOrEqual(700 - 2 * (FIT_PAD_X + CHIP_ROOM_PX));
  });

  test("B-241: Fit still fits a pane too narrow for a page at the smallest zoom step", () => {
    const letter = { width: 612, height: 792 };
    // a 1024 px window leaves the editor's pane 395 px (the rail shows): Fit used to stop at ZOOM_MIN, wider than the pane
    for (const width of [395, 371, 300]) {
      const fit = paneFit(width, 700, letter, true);
      expect(fit).toBeLessThan(ZOOM_MIN);
      expect(fit * 612 * PX_PER_PT + 2 * (FIT_PAD_X + CHIP_ROOM_PX) + RAIL_SPACE_PX).toBeLessThanOrEqual(width);
    }
    expect(fitScale(1, 1, letter)).toBe(FIT_MIN);
  });
});

describe("a block's warnings", () => {
  const warning = "Text prints at 5.8 pt and may be hard to read in print.";
  const r = { ...report("p1", "p1-attacks", 1), fittedSize: 5.8, warnings: [warning] };

  it("shows no tooltip on hover, and keeps the warning in its name and in More", async () => {
    const b = blk("p1-attacks", "attacks", 3, 14, 6, 8);
    const noop = () => {};
    render(
      <div className="le-page">
        <BlockView block={b} cat={CAT} rect={{ x: 0, y: 0, w: 100, h: 100 }} report={r} baseSize={7.5} selected={false} dragging={false}
          swapping={false} overlayOnly onPointerDown={noop} onKeyDown={noop} onFocus={noop} />
      </div>,
    );
    const el = screen.getByRole("group", { name: /Weapons & damage cantrips/ });
    await userEvent.hover(el);
    expect(el.hasAttribute("title")).toBe(false);
    expect(document.querySelector("[title]")).toBeNull();
    expect(el.getAttribute("aria-label")).toContain("Text prints at 5.8 pt and may be hard to read in print");

    render(<BlockMore layout={makeLayout()} block={b} cat={CAT} report={r} onChange={noop} />);
    expect(screen.getAllByRole("note").map((n) => n.textContent)).toContain(warning);
  });
});

describe("Edit layout", () => {
  /** What the Sheet area shows now: the Sheet page over the staged editor, the held picture, the editor's page, or nothing. */
  function picture(): "preview" | "held" | "page" | "blank" {
    if (document.querySelector(".v4-sheet-cover")) return "preview";
    const first = document.querySelector(".le-page");
    if (first?.querySelector("[data-testid='le-held']")) return "held";
    if (first?.querySelector(".le-page-art")) return "page";
    return "blank";
  }

  it("keeps the Sheet preview, then the held page at Fit, then swaps to the editor's page once it is drawn: never blank", async () => {
    const api = new MockApi({ rng: () => 0.5 });
    // The mock engine draws no page pictures; these pages have one, which reports when it is drawn.
    const compose = api.composePreview.bind(api);
    api.composePreview = async (req) => {
      const p = await compose(req);
      return { ...p, pages: p.pages.map((pg) => ({ ...pg, html: `<html><head></head><body class="sheet">${pg.number}</body></html>` })) };
    };
    // A measured pane, so Fit is a real size (jsdom lays nothing out).
    const PANE = { width: 900, height: 1000 };
    const sized = (dim: "clientWidth" | "clientHeight", v: number) => Object.defineProperty(HTMLElement.prototype, dim, {
      configurable: true, get(this: HTMLElement) { return this.classList.contains("le-scroll") ? v : 0; },
    });
    sized("clientWidth", PANE.width);
    sized("clientHeight", PANE.height);
    // The editor's page reports drawn only when the test lets it (its load is held back at the document).
    const loaded = new Set<EventTarget>();
    const heldBack: HTMLElement[] = [];
    let holdPage = true;
    const onLoad = (e: Event) => {
      const el = e.target as HTMLElement;
      if (holdPage && el.classList?.contains("le-page-art")) { e.stopPropagation(); heldBack.push(el); return; }
      loaded.add(el);
    };
    document.addEventListener("load", onLoad, true);
    const seen: string[] = [];
    let previewFrame: Element | null = null;
    const problems: string[] = [];
    const look = () => {
      const now = picture();
      if (seen[seen.length - 1] !== now) seen.push(now);
      // The Sheet preview is never reloaded while it covers the editor (a reload is a dark frame).
      if (now === "preview" && document.querySelector(".v4-sheet-cover iframe") !== previewFrame) problems.push("the preview was reloaded");
      if (now === "held" && !loaded.has(screen.getByTestId("le-held"))) problems.push("the held page showed before it was drawn");
      if (now === "page" && !loaded.has(document.querySelector(".le-page .le-page-art")!)) problems.push("the page showed before it was drawn");
    };
    const watch = new MutationObserver(look);
    try {
      const id = await seededId(api, "Brannoc");
      renderApp("/sheet", { api, openCharacterId: id });
      const user = userEvent.setup();
      previewFrame = await screen.findByTitle("Character sheet preview", undefined, { timeout: EDITOR_LOAD_MS });
      watch.observe(document.body, { subtree: true, childList: true, attributes: true });
      await user.click(await screen.findByRole("button", { name: "Edit layout" }));
      expect(document.querySelector(".v4-sheet-cover iframe")).toBe(previewFrame);

      // The held page shows once drawn, in the first page's own box at Fit.
      await waitFor(() => expect({ now: picture(), seen, problems }).toEqual({ now: "held", seen: ["preview", "held"], problems: [] }), { timeout: EDITOR_LOAD_MS });
      const page = document.querySelector<HTMLElement>(".le-page")!;
      expect(screen.getByTestId("le-held").parentElement).toBe(page);
      expect(screen.getByTestId("le-held").getAttribute("srcdoc")).toContain("body.sheet .page{margin:0;box-shadow:none}");
      const paper = { width: parseFloat(page.style.width), height: parseFloat(page.style.height) };
      const rail = !!document.querySelector(".le-pane.has-rail");
      expect(page.style.transform).toBe(`scale(${paneFit(PANE.width, PANE.height, paper, rail)})`);
      expect(paneFit(PANE.width, PANE.height, paper, rail)).toBeLessThan(1);

      // The editor's page is drawn: the held page goes in one step.
      holdPage = false;
      await waitFor(() => expect(heldBack.length).toBeGreaterThan(0));
      for (const el of heldBack) el.dispatchEvent(new Event("load"));
      await waitFor(() => expect(picture()).toBe("page"), { timeout: EDITOR_LOAD_MS });
      look();
      expect(screen.queryByTestId("le-held")).toBeNull();
      expect(seen).toEqual(["preview", "held", "page"]);
      expect(problems).toEqual([]);
    } finally {
      watch.disconnect();
      document.removeEventListener("load", onLoad, true);
      Reflect.deleteProperty(HTMLElement.prototype, "clientWidth");
      Reflect.deleteProperty(HTMLElement.prototype, "clientHeight");
    }
  });
});

test("the Sheet page covers the opening editor in its own box, and the held page lies over the blocks in the page's box", () => {
  expect(rule(sheetCss, ".v4-sheet.v4-sheet-cover")).toMatch(/position: absolute; inset: 0; z-index: 50; background: var\(--bg\);/);
  expect(rule(editorCss, ".v4-sheet-pane.le-pane .le-held-art")).toMatch(/position: absolute; inset: 0; z-index: 20;/);
});
