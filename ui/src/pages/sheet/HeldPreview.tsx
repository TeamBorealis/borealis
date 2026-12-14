import { framePreviewHtml } from "./previewFrame";

/**
 * The Sheet preview's own render, held over the pane while the layout editor composes its first page (§11 redesign), so
 * Edit layout never flashes an empty page. It is drawn as the preview page draws it, and only for a moment.
 */
export function HeldPreview({ html }: { html: string }) {
  return (
    <div className="le-held" data-testid="le-held" aria-hidden="true">
      <iframe title="Sheet preview (held)" sandbox="" srcDoc={framePreviewHtml(html)} tabIndex={-1} />
    </div>
  );
}
