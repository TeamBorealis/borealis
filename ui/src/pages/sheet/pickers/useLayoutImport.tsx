import { type ReactNode, useCallback, useState } from "react";
import type { LayoutConflict, LayoutImportResult } from "../../../api/types/sheetLayout";
import { MessageBox, useToast } from "../../../components";
import { fileToBase64 } from "../../../lib/files";
import { importSummary } from "./layoutFiles";
import { useApi } from "../../../state/ApiContext";
import { errorMessage } from "../../../state/useAsync";

interface Pending { bytes: string; fileName: string; existing: string }

/**
 * Import a `.sheet-layout.json` (§10): validated by the backend, the report shown, and "Replace" or "Keep both" asked
 * when a layout with the same id is already here. Returns `start(file)`, `startRead` for a file the backend read, and the dialogs to render.
 */
export function useLayoutImport(onDone: (r: LayoutImportResult) => void): {
  start: (file: File) => Promise<void>;
  /** A file already read (a native pick): its contents as base64. */
  startRead: (bytesBase64: string, fileName: string) => Promise<void>;
  dialogs: ReactNode;
} {
  const api = useApi();
  const toast = useToast();
  const [pending, setPending] = useState<Pending | null>(null);
  const [report, setReport] = useState<LayoutImportResult | null>(null);

  const finish = useCallback((r: LayoutImportResult) => {
    onDone(r);
    if (r.problems.length) setReport(r);
    else toast.push(importSummary(r));
  }, [onDone, toast]);

  const run = useCallback(async (bytes: string, fileName: string, onConflict?: LayoutConflict) => {
    try {
      const r = await api.importLayout({ bytesBase64: bytes, fileName, ...(onConflict ? { onConflict } : {}) });
      if (r.status === "conflict") setPending({ bytes, fileName, existing: r.existingName ?? r.layout.name });
      else finish(r);
    } catch (e) { toast.push(errorMessage(e), "error"); }
  }, [api, finish, toast]);

  const start = useCallback(async (file: File) => {
    try { await run(await fileToBase64(file), file.name); } catch (e) { toast.push(errorMessage(e), "error"); }
  }, [run, toast]);

  const dialogs = (
    <>
      {pending && (
        <MessageBox title="Layout already here" cancelId="cancel"
          message={`"${pending.existing}" has the same id as this file. Replace it, or keep both?`}
          buttons={[{ id: "replace", label: "Replace" }, { id: "keepBoth", label: "Keep both" }, { id: "cancel", label: "Cancel" }]}
          onResult={(id) => { const p = pending; setPending(null); if (id === "replace" || id === "keepBoth") void run(p.bytes, p.fileName, id); }} />
      )}
      {report && (
        <MessageBox title="Layout imported" cancelId="ok" buttons={[{ id: "ok", label: "OK" }]} onResult={() => setReport(null)}
          message={<><p>{importSummary(report)}</p><ul className="sl-report">{report.problems.map((p, i) => <li key={i}>{p.message}</li>)}</ul></>} />
      )}
    </>
  );
  return { start, startRead: run, dialogs };
}
