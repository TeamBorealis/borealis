import type { EditorToast } from "./useEditorFeedback";

/** The editor's toasts (bottom end): text and, after a swap or a removal, Undo for 7 s (§11.3). */
export function EditorToasts({ toasts, onDismiss }: { toasts: EditorToast[]; onDismiss(id: number): void }) {
  if (!toasts.length) return null;
  return (
    <div className="le-toasts">
      {toasts.map((t) => (
        <div key={t.id} className={`le-toast ${t.tone}`} role={t.tone === "error" ? "alert" : "status"} data-testid="le-toast">
          <span>{t.text}</span>
          {t.undo && <button type="button" className="le-btn" onClick={() => { t.undo?.(); onDismiss(t.id); }}>Undo</button>}
          <button type="button" className="le-x" aria-label="Dismiss" onClick={() => onDismiss(t.id)}>×</button>
        </div>
      ))}
    </div>
  );
}
