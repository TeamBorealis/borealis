import type { EditorToast } from "./useEditorFeedback";

/**
 * The editor's toasts (bottom end): text and, after a swap or a removal, Undo for 7 s (§11.3). They are not live regions:
 * every toast's text is also spoken once by the editor's live region, so a screen reader does not hear it twice.
 */
export function EditorToasts({ toasts, onDismiss }: { toasts: EditorToast[]; onDismiss(id: number): void }) {
  if (!toasts.length) return null;
  return (
    <div className="le-toasts">
      {toasts.map((t) => (
        <div key={t.id} className={`le-toast ${t.tone}`} data-testid="le-toast">
          <span>{t.text}</span>
          {t.undo && <button type="button" className="le-btn" onClick={() => { t.undo?.(); onDismiss(t.id); }}>Undo</button>}
          <button type="button" className="le-x" aria-label="Dismiss message" onClick={() => onDismiss(t.id)}>×</button>
        </div>
      ))}
    </div>
  );
}
