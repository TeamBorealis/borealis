import { render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { SafeHtml, sanitizeHtml } from "../components/SafeHtml";
import { parseRules, readCss } from "./cssRules";

/**
 * GitHub #86 (reported by Tjop Vaoxad): descriptions lost their formatting. The client sanitiser replaced every tag off its
 * list (the `div` and `h5` an injected feature reference expands to, and everything inside them, tables included) with
 * its bare text, and dropped Aurora's `span.feature` run-in names to plain text. It now unwraps an unknown tag (its children
 * stay and are sanitised too), keeps headings, and keeps the description classes Aurora's stylesheet styles.
 */

/** What `<div element="..."/>` expands to (borealis-engine inject.rs): an h5 heading, then the feature's text. */
const INJECTED =
  "<p>Intro.</p><div><h5>TEST FEATURE</h5><p>First line.</p>" +
  "<table><thead><tr><th>Level</th><th>Spells</th></tr></thead><tbody><tr><td>3rd</td><td>alpha, beta</td></tr></tbody></table></div>";

const doc = (html: string) => {
  const d = document.createElement("div");
  d.innerHTML = sanitizeHtml(html);
  return d;
};

describe("sanitizeHtml keeps a description's structure (GitHub #86)", () => {
  it("a nested div with an h5, paragraphs and a table survives as structure", () => {
    const d = doc(INJECTED);
    expect(d.querySelector("div > h5")?.textContent).toBe("TEST FEATURE");
    expect(d.querySelector("h5 + p")?.textContent).toBe("First line.");
    expect([...d.querySelectorAll("th")].map((c) => c.textContent)).toEqual(["Level", "Spells"]);
    expect([...d.querySelectorAll("tbody td")].map((c) => c.textContent)).toEqual(["3rd", "alpha, beta"]);
  });

  it("an unknown wrapper is unwrapped: its children stay and are still sanitised", () => {
    const d = doc('<center><p>Kept <b>bold</b></p><table><tr><td><a href="javascript:x()">link</a></td></tr></table></center>');
    expect(d.querySelector("center")).toBeNull();
    expect(d.querySelector("p > b")?.textContent).toBe("bold");
    expect(d.querySelector("td")?.textContent).toBe("link");
    expect(d.querySelector("a")).toBeNull();
  });

  it("span.feature keeps its class as a run-in name; other attributes and classes go", () => {
    const d = doc('<p><span class="feature" style="color:red" onclick="x()">Keen Sight.</span>You see far.<br /><span class="bogus">Plain</span></p>');
    const name = d.querySelector("span.feature");
    expect(name?.textContent).toBe("Keen Sight.");
    expect(name?.getAttribute("style")).toBeNull();
    expect(name?.getAttribute("onclick")).toBeNull();
    expect(d.querySelector("span.bogus")).toBeNull();
    expect(d.querySelector("span:not([class])")?.textContent).toBe("Plain");
  });

  it("scripts, styles, handlers and links are still stripped", () => {
    const out = sanitizeHtml(
      '<div onclick="x()"><h5 onmouseover="y()">T</h5><script>alert(1)</script><style>p{}</style>' +
      '<img src=x onerror=z><a href="https://example.invalid" data-x="1">t</a><iframe src="https://example.invalid"></iframe></div>',
    );
    expect(out).not.toMatch(/script|alert|<style|onclick|onmouseover|onerror|<img|<a|href|data-x|iframe/i);
    expect(out).toBe("<div><h5>T</h5>t</div>");
  });

  it("table cells keep small numeric spans only", () => {
    const out = sanitizeHtml('<table><tr><td colspan="2">a</td><td rowspan="x">b</td><td colspan="999">c</td></tr></table>');
    expect(out).toContain('<td colspan="2">a</td>');
    expect(out).toContain("<td>b</td>");
    expect(out).toContain("<td>c</td>");
  });

  it("h1 and h2 become the pane's h3 section heading", () => {
    const d = doc("<h1>Big</h1><h2>Less</h2><h6>Small</h6>");
    expect([...d.children].map((c) => c.tagName)).toEqual(["H3", "H3", "H6"]);
  });
});

describe("a description renders as Aurora shows it (GitHub #86)", () => {
  it("the injected feature's heading, text and table render as elements, not one run of text", () => {
    render(<SafeHtml html={INJECTED} />);
    expect(screen.getByRole("heading", { level: 5, name: "TEST FEATURE" })).toBeTruthy();
    const table = screen.getByRole("table");
    expect(within(table).getAllByRole("cell").map((c) => c.textContent)).toEqual(["3rd", "alpha, beta"]);
  });

  it("the stylesheet sets span.feature as a bold italic run-in name and styles h5 and h6", () => {
    const rules = parseRules(readCss("styles/components.css"));
    const body = (selector: string) => rules.find((r) => r.selectors.includes(selector))?.body ?? "";
    expect(body(".rich .feature")).toMatch(/font-weight:\s*(bold|600|700)/);
    expect(body(".rich .feature")).toMatch(/font-style:\s*italic/);
    expect(body(".rich h5")).toMatch(/font-weight/);
    expect(body(".rich h6")).toMatch(/font-weight/);
  });
});
