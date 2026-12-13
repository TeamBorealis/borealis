/**
 * #87: the open layout editor takes layout files the app is handed. On the desktop app the OS drop never reaches the
 * editor's own drop handler: the backend takes the native drop and sends `files:dropped` to the window-wide import
 * (GlobalImport), and "Open with" arrives there too. While the editor shows, it claims those layout files, so they open
 * in the editor (with its Replace / Keep both question) instead of only joining My layouts.
 */
type LayoutFileTarget = (file: File) => void;

let target: LayoutFileTarget | null = null;

/** Claim layout files for the open editor; the returned function releases the claim. */
export function claimLayoutFiles(t: LayoutFileTarget): () => void {
  target = t;
  return () => { if (target === t) target = null; };
}

/** The open editor's import, or null when no editor shows. */
export function layoutFileTarget(): LayoutFileTarget | null {
  return target;
}
