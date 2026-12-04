import DOMPurify from "dompurify";

/**
 * Formatting tags a description keeps. Any other tag is unwrapped: its children stay and are sanitised in turn
 * (GitHub #86: an injected feature reference is a `div` with an `h5` heading, often around a table). Scripts, styles,
 * frames and the like go with their content (DOMPurify's FORBID_CONTENTS).
 */
const ALLOWED_TAGS = [
  "p", "br", "hr", "b", "strong", "i", "em", "u", "s", "sup", "sub", "small", "code", "span", "div", "blockquote",
  "ul", "ol", "li", "dl", "dt", "dd", "table", "caption", "thead", "tbody", "tfoot", "tr", "th", "td",
  "h1", "h2", "h3", "h4", "h5", "h6",
];

/**
 * The classes of Aurora's description stylesheet that content uses (span.feature run-in names, flavour text, reference
 * boxes, unstyled lists); every other class is dropped. Styled under `.rich` in styles/components.css. Keep in step with
 * DESCRIPTION_CLASSES in borealis-engine text.rs, which the backend sanitisers use.
 */
export const DESCRIPTION_CLASSES: ReadonlySet<string> = new Set([
  "feature", "update-feature", "feature-unindent", "emphasis", "flavor", "indent", "underline", "caption", "reference",
  "sidebar", "unstyled", "mb", "class-features",
]);

const MAX_CELL_SPAN = 20;
const SPAN_ATTRS = new Set(["colspan", "rowspan"]);

type Purifier = ReturnType<typeof DOMPurify>;
let purifier: Purifier | null = null;

function keptClasses(value: string): string {
  return value.split(/\s+/).filter((c) => DESCRIPTION_CLASSES.has(c)).join(" ");
}

function isCellSpan(node: Element, value: string): boolean {
  const n = /^\d{1,2}$/.test(value.trim()) ? Number(value) : 0;
  return (node.tagName === "TD" || node.tagName === "TH") && n >= 1 && n <= MAX_CELL_SPAN;
}

function purify(): Purifier {
  if (purifier) return purifier;
  const p = DOMPurify(window);
  p.addHook("uponSanitizeAttribute", (node, data) => {
    if (data.attrName === "class") {
      const kept = keptClasses(data.attrValue);
      data.attrValue = kept;
      data.keepAttr = kept !== "";
    } else if (SPAN_ATTRS.has(data.attrName)) {
      data.keepAttr = isCellSpan(node, data.attrValue);
    }
  });
  purifier = p;
  return p;
}

/** The fragment with each h1 / h2 (they would outsize the pane's own title) replaced by an h3, the pane's section heading. */
function demoteHeadings(fragment: DocumentFragment): DocumentFragment {
  for (const heading of [...fragment.querySelectorAll("h1, h2")]) {
    const h3 = fragment.ownerDocument.createElement("h3");
    h3.append(...heading.childNodes);
    heading.replaceWith(h3);
  }
  return fragment;
}

/** Defensive client-side allow-list sanitiser (the backend sanitises too). */
export function sanitizeHtml(html: string): string {
  if (typeof window === "undefined" || typeof DOMParser === "undefined") return "";
  const fragment = purify().sanitize(html, {
    ALLOWED_TAGS,
    ALLOWED_ATTR: ["class", "colspan", "rowspan"],
    ALLOW_DATA_ATTR: false,
    ALLOW_ARIA_ATTR: false,
    RETURN_DOM_FRAGMENT: true,
  });
  const out = document.createElement("div");
  out.append(demoteHeadings(fragment));
  return out.innerHTML;
}

export function SafeHtml({ html }: { html: string }) {
  return <div className="rich" dangerouslySetInnerHTML={{ __html: sanitizeHtml(html) }} />;
}
