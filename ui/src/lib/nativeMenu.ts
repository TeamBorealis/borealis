/**
 * The web view's own right-click menu (Back, Reload, Save as, Print) means nothing in the app (GitHub #143). It opens only
 * where it has a use: in text fields and editors, for paste and spelling, and on selected text, for copy. A part with a
 * menu of its own has handled the event already.
 */

/** Inputs without text: a right-click there has nothing to cut, copy or paste. */
const NO_TEXT_INPUT = /^(?:button|checkbox|color|file|hidden|image|radio|range|reset|submit)$/i;

function editable(el: Element): boolean {
  const field = el.closest("input, textarea");
  if (field instanceof HTMLInputElement) return !NO_TEXT_INPUT.test(field.type);
  if (field) return true;
  return el.closest('[contenteditable]:not([contenteditable="false"])') !== null;
}

const hasSelection = (doc: Document): boolean => {
  const s = doc.getSelection();
  return !!s && !s.isCollapsed && s.toString().trim() !== "";
};

/** Does the selected text run through `el`? */
function selectionMeets(doc: Document, el: Element): boolean {
  const s = doc.getSelection();
  return !!s && Array.from({ length: s.rangeCount }, (_, n) => s.getRangeAt(n)).some((r) => r.intersectsNode(el));
}

/** Keeps the web view's menu to text fields and selected text; the returned function takes the guard off again. */
export function installNativeMenuGuard(doc: Document = document): () => void {
  // macOS selects the word under the pointer before it sends the event, so what was selected before the press decides.
  let before: boolean | null = null;
  const onMouseDown = (e: MouseEvent) => { before = e.button === 2 || e.ctrlKey ? hasSelection(doc) : null; };
  const onContextMenu = (e: MouseEvent) => {
    const selected = before ?? hasSelection(doc);
    before = null;
    if (!(e.target instanceof Element) || editable(e.target)) return;
    if (!selected && hasSelection(doc)) doc.getSelection()?.removeAllRanges();
    if (e.defaultPrevented || (selected && selectionMeets(doc, e.target))) return;
    e.preventDefault();
  };
  doc.addEventListener("mousedown", onMouseDown, true);
  doc.addEventListener("contextmenu", onContextMenu);
  return () => {
    doc.removeEventListener("mousedown", onMouseDown, true);
    doc.removeEventListener("contextmenu", onContextMenu);
  };
}
