import { useCallback, useEffect, useState } from "react";
import type { SheetShare } from "../../../api/contract";
import { downloadBase64 } from "../../../lib/files";
import { phoneOs } from "../../../lib/phone";
import { shareBase64File } from "../../../lib/webShare";
import { useApi } from "../../../state/ApiContext";
import { errorMessage } from "../../../state/useAsync";

/** What the last share said: a status line, or an alert for a failure. */
export interface LayoutShareNote { text: string; error: boolean }

export interface LayoutShareState {
  /** False while the Android share sheet opens, or (elsewhere) until the file is in hand. */
  ready: boolean;
  note: LayoutShareNote | null;
  share(): void;
}

/**
 * Phones (§10, §12; user, 2026-12-13): Share layout, the same way the sheet preview shares the PDF (`PhonePreview`).
 * Android opens the system share sheet from the backend within the tap. Elsewhere the file is fetched as the layout is
 * picked, so the tap can hand it to the web view's share sheet while it still has the tap's user activation.
 */
export function useLayoutShare(layoutId: string | null, characterId: string | null): LayoutShareState {
  const api = useApi();
  const android = phoneOs() === "android";
  const [file, setFile] = useState<SheetShare | null>(null);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<LayoutShareNote | null>(null);
  const args = useCallback(() => ({ layoutId: layoutId ?? "", ...(characterId ? { characterId } : {}) }), [characterId, layoutId]);

  useEffect(() => {
    setFile(null);
    if (android || !layoutId) return;
    let live = true;
    api.shareLayout(args())
      .then((r) => { if (live && r.dataBase64) setFile(r); })
      .catch((e: unknown) => { if (live) setNote({ text: errorMessage(e), error: true }); });
    return () => { live = false; };
  }, [android, api, args, layoutId]);

  const handOver = useCallback(async (r: SheetShare) => {
    const done = await shareBase64File(r.fileName, r.mime, r.dataBase64 ?? "");
    if (done === "shared") setNote({ text: `Shared ${r.fileName}.`, error: false });
    if (done === "unsupported") { downloadBase64(r.fileName, r.mime, r.dataBase64 ?? ""); setNote({ text: `Exported ${r.fileName}.`, error: false }); }
  }, []);

  const shareAndroid = useCallback(async () => {
    setBusy(true);
    try {
      const r = await api.shareLayout(args());
      if (r.shared) setNote({ text: `Opened the share sheet for ${r.fileName}.`, error: false });
      else await handOver(r);
    } finally { setBusy(false); }
  }, [api, args, handOver]);

  const share = useCallback(() => {
    if (!layoutId) return;
    setNote(null);
    const run = android ? shareAndroid() : file ? handOver(file) : Promise.resolve();
    run.catch((e: unknown) => setNote({ text: errorMessage(e), error: true }));
  }, [android, file, handOver, layoutId, shareAndroid]);

  const ready = !!layoutId && (android ? !busy : !!file);
  return { ready, note, share };
}
