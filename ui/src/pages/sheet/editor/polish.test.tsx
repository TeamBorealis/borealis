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
import { fitScale, paneFit, RAIL_SPACE_PX } from "./zoom";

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
  it("keeps the preview's own render on screen until the editor's first page is drawn", async () => {
    const api = new MockApi({ rng: () => 0.5, sheetLayouts: true });
    // The mock engine draws no page pictures; these pages have one, which reports when it is drawn.
    const compose = api.composePreview.bind(api);
    api.composePreview = async (req) => {
      const p = await compose(req);
      return { ...p, pages: p.pages.map((pg) => ({ ...pg, html: `<html><head></head><body class="sheet">${pg.number}</body></html>` })) };
    };
    const id = await seededId(api, "Brannoc");
    renderApp("/sheet", { api, openCharacterId: id });
    const user = userEvent.setup();
    await screen.findByTitle("Character sheet preview", undefined, { timeout: EDITOR_LOAD_MS });
    await user.click(await screen.findByRole("button", { name: "Edit layout" }));
    // From the first frame of the editor (its chunk loading included) the pane shows the preview's render.
    await waitFor(() => expect(screen.getByTestId("le-held")).toBeTruthy(), { timeout: EDITOR_LOAD_MS });
    expect(screen.getByTestId("le-held").querySelector("iframe")?.getAttribute("srcdoc")).toBeTruthy();
    // jsdom reports the page picture drawn as soon as it is in the page; the preview goes then (well before the hold's
    // time limit).
    await waitFor(() => expect(document.querySelector(".le-page-art")).toBeTruthy(), { timeout: EDITOR_LOAD_MS });
    await waitFor(() => expect(screen.queryByTestId("le-held")).toBeNull());
  });
});

test("the held preview is drawn as the preview pane draws it", () => {
  expect(rule(sheetCss, ".le-held")).toMatch(/padding: 0 5px 0 10px;/);
  expect(rule(sheetCss, ".v4-sheet-pane")).toMatch(/padding: 0 5px 0 10px;/);
});
