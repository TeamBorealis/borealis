import { useEffect, useState } from "react";
import { useLocation, useNavigate } from "react-router";
import type { ContentProgress, ImportPreview, BookRuleset, PreviewBook, UnresolvedRef } from "../../api/contract";
import { Alert, Button, Modal, ProgressBar, useConfirm, useToast } from "../../components";
import { ComboBox, Expander } from "../../components/controls";
import { BOTH_HELP, EDITION_OPTIONS } from "./BookEdition";
import { useApi } from "../../state/ApiContext";
import { closeInstallReport, dismissImportPreview, setImportBusy, showInstallReport, useImportPreviewState } from "../../state/importPreview";
import { errorMessage } from "../../state/useAsync";
import { addIndexSources } from "./addIndexSource";
import { sourceConsentText, sourcesConsentText } from "./IndexesTab";
import { ImportIssues } from "./ImportIssues";
import { ImportReportDialog } from "./ImportReportDialog";
import { wordList } from "./wordList";

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** Names shown in a sentence before "and N more". */
const NAMES_SHOWN = 5;
/** "A", "A and B", "A, B and C", "A, B, C, D, E and 3 more". */
const listWords = (names: readonly string[]): string => {
  const shown = names.slice(0, NAMES_SHOWN);
  const more = names.length - shown.length;
  return wordList(more > 0 ? [...shown, `${more} more`] : shown);
};

/** H1OPU (spec 10.3): what Replace takes from local characters, in plain words. */
export function replaceWarning(drops: readonly string[], users: readonly string[]): string {
  const many = drops.length > 1;
  return `This file doesn't have ${listWords(drops)}, which ${listWords(users)} ${users.length > 1 ? "use" : "uses"}. `
    + `Replacing the pack removes ${many ? "them" : "it"}, and ${users.length > 1 ? "those characters lose" : `${users[0]} loses`} `
    + `${many ? "those choices" : "that choice"}. Your current pack is kept in the trash for 30 days.`;
}

/** One unresolved id: who uses it, in which files, and (issue 8) the loaded book its id names but that lacks it. */
function RefItem({ u }: { u: UnresolvedRef }) {
  const more = u.count > u.referencedBy.length ? ` and ${u.count - u.referencedBy.length} more` : "";
  return (
    <li>{u.target}
      <span className="muted small"> used by {u.referencedBy.join(", ")}{more}{u.files.length > 0 && ` (${u.files.join(", ")})`}</span>
      {u.knownSource && <span className="muted small"> {u.knownSource} is loaded but has no element with this id: it may be misspelled, or a file of that book is missing.</span>}
    </li>
  );
}

/** IM14: each book of the import with its rules edition, which the user may change before Install. */
function BookEditions({ books, chosen, onChange }: { books: PreviewBook[]; chosen: Record<string, BookRuleset>; onChange: (name: string, r: BookRuleset) => void }) {
  return (
    <fieldset className="v4-imp-books" aria-label="Books and their rules edition">
      <legend>Rules edition</legend>
      <p className="muted small">Each book is 2014 rules unless it says otherwise: its &quot;D&amp;D 5.5e&quot; mark, or its name or description saying 2024, makes it 2024; naming both editions makes it Both editions. {BOTH_HELP} Change a wrong guess here or later on the Sources page.</p>
      {books.map((b, i) => (
        <div key={b.name} className="v4-imp-book">
          <label htmlFor={`v4-imp-book-${i}`}>{b.name}</label>
          <ComboBox id={`v4-imp-book-${i}`} options={EDITION_OPTIONS} value={chosen[b.name] ?? b.edition} onChange={(v) => onChange(b.name, v as BookRuleset)} />
          {b.setByUser && <span className="muted small">your earlier choice</span>}
        </div>
      ))}
    </fieldset>
  );
}

/** What an import would add, shown before anything is installed: counts by type, grouped problems, unresolved references. */
export function ImportPreviewDialog({ preview }: { preview: ImportPreview }) {
  const api = useApi();
  const toast = useToast();
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const { busy } = useImportPreviewState();
  const homebrew = preview.homebrew;
  const none = preview.converted === 0 && !preview.homebrew; // a homebrew pack file installs even with only its book
  const confirm = useConfirm();
  const indexes = none ? preview.indexSources ?? [] : [];
  const sources = indexes.flatMap((i) => (i.url ? [{ fileName: i.fileName, url: i.url }] : []));
  const noAddress = indexes.filter((i) => !i.url).map((i) => i.fileName);
  const several = sources.length > 1;
  const [progress, setProgress] = useState<ContentProgress | null>(null);
  useEffect(() => api.subscribe("content:progress", setProgress), [api]);
  /** .index files have nothing to import here: add them as content sources and download what they list, as Indexes > Fetch does. */
  const addSources = async () => {
    if (!sources.length) return;
    const known = await api.listIndexes().catch(() => []);
    const hosts = [...new Set(sources.filter((s) => !known.some((i) => i.url === s.url)).map((s) => new URL(s.url).host))];
    if (hosts.length) {
      const consent = several
        ? { title: `Add ${sources.length} content sources`, body: sourcesConsentText(hosts), confirmLabel: "Add sources" }
        : { title: "Add content source", body: sourceConsentText(hosts[0]!), confirmLabel: "Add source" };
      if ((await confirm(consent)) !== "confirm") return;
    }
    setImportBusy(true);
    const r = await addIndexSources(api, sources.map((s) => s.url));
    toast.push(r.text, r.tone);
    if (r.tone === "error") { setImportBusy(false); return; }
    dismissImportPreview(api);
    navigate("/content");
  };
  const [editions, setEditions] = useState<Record<string, BookRuleset>>({});
  /** `asCopy` (spec 14.2): a homebrew pack file imported as a copy, with a new code and ids. */
  const install = async (asCopy = false) => {
    setImportBusy(true);
    try {
      const changed = Object.fromEntries(preview.books.filter((b) => editions[b.name] && editions[b.name] !== b.edition).map((b) => [b.name, editions[b.name]!]));
      const r = await api.installImportPreview({ previewId: preview.previewId, ...(Object.keys(changed).length ? { editions: changed } : {}), ...(asCopy ? { asCopy } : {}) });
      toast.push(r.pack ? `Imported "${r.pack.name}" (${plural(r.report.converted, "element")}).` : "Nothing was imported.", r.pack ? "info" : "error");
      showInstallReport(r.report);
      // a homebrew pack imported from the creator opens there, editable
      navigate(homebrew && r.pack && pathname.startsWith("/homebrew") ? `/homebrew/${encodeURIComponent(r.pack.id)}` : "/content");
    } catch (e) { setImportBusy(false); toast.push(errorMessage(e), "error"); }
  };
  /** Replace asks first when local characters use elements the file lacks (H1OPU). */
  const replace = async () => {
    const users = homebrew?.replaceUsedBy ?? [];
    if (users.length > 0) {
      const body = replaceWarning(homebrew?.replaceDrops ?? [], users.map((u) => u.name));
      if ((await confirm({ title: "Replace the pack?", body, confirmLabel: "Replace", danger: true })) !== "confirm") return;
    }
    await install(false);
  };
  const copyOnly = !!homebrew && homebrew.codeTaken && !preview.replacesExisting;
  const installButtons = homebrew && preview.replacesExisting
    ? <><Button disabled={busy} onClick={() => void install(true)}>Import as a copy</Button><Button variant="primary" disabled={busy} onClick={() => void replace()}>Replace</Button></>
    : copyOnly
      ? <Button variant="primary" disabled={busy} onClick={() => void install(true)}>Import as a copy</Button>
      : <Button variant="primary" disabled={none || busy} onClick={() => void install()}>Install</Button>;
  const summaryLine = homebrew
    ? `${plural(preview.converted, "element")} will be added as the homebrew pack "${copyOnly ? homebrew.copyName : preview.packName}", editable in Homebrew.`
    : `${plural(preview.converted, "element")} from ${plural(preview.fileCount, "file")} will be added as "${preview.packName}".`;
  const sourceLine = several
    ? `${listWords(sources.map((s) => s.fileName))} list files to download. Add them as content sources to get them.`
    : `${sources[0]?.fileName ?? preview.packName} lists files to download. Add it as a content source to get them.`;
  const { errors, warnings } = preview.summary;
  return (
    <Modal title="Import preview" wide className="aur-rep-dlg" onClose={() => dismissImportPreview(api)}
      footer={<><Button onClick={() => dismissImportPreview(api)}>Cancel</Button>{sources.length
        ? <Button variant="primary" disabled={busy} onClick={() => void addSources()}>{several ? "Add as sources" : "Add as source"}</Button>
        : installButtons}</>}>
      <div className="stack">
        <Alert tone={sources.length ? "info" : none ? "danger" : errors ? "warning" : "success"}>
          {sources.length ? sourceLine : none ? `Nothing in ${preview.packName} can be imported.` : summaryLine}
          {noAddress.length > 0 && ` ${listWords(noAddress)} ${noAddress.length > 1 ? "have" : "has"} no download address, so ${noAddress.length > 1 ? "they" : "it"} can't be added as a source.`}
          {!none && preview.skipped > 0 && ` ${preview.skipped} skipped.`}
        </Alert>
        {sources.length > 0 && busy && progress && progress.phase !== "done" && <div><ProgressBar label="Update progress" value={progress.done} max={Math.max(1, progress.total)} /><span className="small muted" role="status">{progress.message}</span></div>}
        {preview.replacesExisting && !none && !homebrew && <Alert tone="warning">An installed pack named "{preview.packName}" will be replaced.</Alert>}
        {homebrew && preview.replacesExisting && <Alert tone="warning">You already have the pack "{preview.packName}". Replace it (your copy is kept in the trash for 30 days), or import this one as a copy, "{homebrew.copyName}".</Alert>}
        {copyOnly && <Alert tone="warning">Another pack already uses the code {homebrew?.code}, so this one is imported as a copy.</Alert>}
        {!none && preview.books.length > 0 && <BookEditions books={preview.books} chosen={editions} onChange={(name, r) => setEditions({ ...editions, [name]: r })} />}
        {preview.counts.length > 0 && (
          <Expander title="Converted">
            <ul className="v4-impcounts" aria-label="Converted elements">
              {preview.counts.map((c) => <li key={c.type}><span>{c.type}</span><strong>{c.count}</strong></li>)}
            </ul>
          </Expander>
        )}
        {(errors > 0 || warnings > 0 || preview.summary.infos > 0) && (
          <p className="muted" role="status">{plural(errors, "error")}, {plural(warnings, "warning")}, {plural(preview.summary.infos, "note")}.</p>
        )}
        <ImportIssues issues={preview.diagnostics} />
        {preview.diagnosticsTruncated && <p className="muted small">Only the first problems are listed.</p>}
        {preview.unresolvedTotal > 0 && (
          <Expander title={`Unresolved references (${preview.unresolvedTotal})`} defaultOpen>
            <p>Neither this import nor your installed content has these ids, so what uses them will be missing. Import the content they come from, or install anyway and add it later.</p>
            <ul className="v4-impdiag" aria-label="Unresolved references">
              {preview.unresolved.map((u) => <RefItem key={u.target} u={u} />)}
            </ul>
          </Expander>
        )}
        {preview.conditionsTotal > 0 && (
          <Expander title={`Conditions on content you don't have (${preview.conditionsTotal})`} defaultOpen={false}>
            <p>Requirements that test for these ids work as written without them (for example &quot;not a Darkmarked character&quot;), so nothing is missing. They matter only once you add the content that defines them.</p>
            <ul className="v4-impdiag" aria-label="Conditions on content you don't have">
              {preview.conditions.map((u) => <RefItem key={u.target} u={u} />)}
            </ul>
          </Expander>
        )}
      </div>
    </Modal>
  );
}

/** Mounted once (by GlobalImport) so every entry point opens the same dialog; then the install report when it has issues. */
export function ImportPreviewHost() {
  const { preview, report } = useImportPreviewState();
  if (preview) return <ImportPreviewDialog preview={preview} />;
  return report ? <ImportReportDialog title="Import report" reports={[report]} onClose={closeInstallReport} /> : null;
}
