import { type KeyboardEvent, type MouseEvent, useRef } from "react";
import { ConvertedTag, editionMarks, EditionNotes, EditionSuffix, PREREQ_UNMET_TEXT, PrereqUnmetMark } from "../../components";
import { usePhone } from "../../lib/phone";
import type { ShownRow, VersionLike } from "../../lib/versions";
import { useApi } from "../../state/ApiContext";
import { useAsync } from "../../state/useAsync";
import { useCharacter } from "../../state/CharacterContext";
import { VersionButton } from "./VersionMenu";

/** Plain-text source of an element, with its edition mark (footer lines and rows the option list no longer carries). */
export function ElementSource({ id }: { id: string }) {
  const api = useApi();
  const { snapshot } = useCharacter();
  const el = useAsync(() => api.getElement({ elementId: id }), [api, id]);
  const d = el.data;
  if (!d) return null;
  const only = d.rulesets.length === 1 ? d.rulesets[0]! : null;
  const other = only && snapshot && only !== snapshot.ruleset ? only : undefined;
  return <>{d.sourceName}<EditionSuffix marks={editionMarks({ edition: other })} sourceName={d.sourceName} /></>;
}

const levelText = (v: VersionLike) => (v.level === undefined ? "" : v.level === 0 ? "Cantrip" : `Level ${v.level}`);

/** Sec. 1.4: "<name>, <source>[, 2014 rules], <n> versions" (plus the spell level on spell rows, the mastery on mastery rows). */
export function rowLabel(row: ShownRow, mastery: string | null = null): string {
  const v = row.shown;
  const marks = editionMarks(v);
  const n = row.versions.length;
  return [row.name, levelText(v), mastery ? `${mastery} mastery` : "", v.sourceName ?? "", marks.badge ? `${marks.badge} rules` : "", n > 1 ? `${n} versions` : "",
    v.prerequisitesUnmet ? PREREQ_UNMET_TEXT : "", v.selectionCost !== undefined ? `${v.selectionCost} selection points` : ""]
    .filter(Boolean).join(", ");
}

interface Props {
  row: ShownRow;
  /** List-rule slot: entries are not elements and have no source to look up. */
  listSlot: boolean;
  showDescription: boolean;
  /** The list has a version column (some visible row has versions): every row draws its cell. */
  versionColumn: boolean;
  highlighted: boolean;
  menuOpen: boolean;
  notesOpen: boolean;
  /** Id of the converted-notes element (unique on the page). */
  notesId: string;
  onToggleNotes: () => void;
  onDescribe: () => void;
  onChoose: () => void;
  onOpenMenu: (anchor: HTMLElement) => void;
  onKeyNav: (e: KeyboardEvent<HTMLButtonElement>) => void;
  /** A7 / TV2 (A12), phone mastery pickers: the row's weapon mastery property ("Topple") on the source line. */
  mastery?: string | null;
  /** TV2 (A12), phones: every row of the list shares one source, so the line drops it (the accessible name keeps it). */
  hideSource?: boolean;
  /** A picker that keeps several choices (the creator's multi-select pickers): each row is a check box that a tap turns on
   * and off. On phones a tap anywhere on the row toggles it (and describes it); the trailing mark is a square check box. */
  multiple?: boolean;
}

/** One picker row (B-55): one name, its shown version's source and edition mark, and the version column. */
export function PickerRow({ row, listSlot, showDescription, versionColumn, highlighted, menuOpen, notesOpen, notesId, onToggleNotes, onDescribe, onChoose, onOpenMenu, onKeyNav, mastery = null, hideSource = false, multiple = false }: Props) {
  const verRef = useRef<HTMLButtonElement | null>(null);
  const v = row.shown;
  const sel = row.chosen !== null;
  const disabled = !!v.disabledReason;
  const marks = editionMarks(v);
  const multi = row.versions.length > 1;
  const onSource = (e: MouseEvent) => multi && (e.target as Element).closest(".pick-src-name") !== null;
  const level = levelText(v);
  const phone = usePhone();
  return (
    // a multi-select row shows it is chosen by its check box (spec 5.1, the Magic grid), not the described row's highlight
    <li className={`pick-row ${sel && !multiple ? "selected" : ""} ${sel && multiple ? "checked" : ""} ${highlighted ? "hl" : ""} ${marks.converted ? "is-converted" : ""}`} data-row={row.name}>
      {/* Desktop multi-select (spec 5.1: "Multi-select pickers show check boxes (Magic grid)"): the Magic grid's leading
          check box picks and clears the row; a click on the name still only describes it. Phones use the trailing mark. */}
      {multiple && !phone && (
        <span className="pick-ck">
          <input type="checkbox" className="ap-check" aria-label={`Choose ${row.name}`} checked={sel} disabled={disabled} title={v.disabledReason}
            onChange={() => onChoose()} />
        </span>
      )}
      <button type="button" className="pick-main" aria-pressed={sel} aria-disabled={disabled || undefined} title={v.disabledReason}
        aria-label={rowLabel(row, mastery)}
        onClick={(e) => {
          if (onSource(e)) { onOpenMenu(verRef.current ?? e.currentTarget); return; }
          onDescribe();
          if (multiple && phone && !disabled) onChoose();
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") { e.preventDefault(); if (!disabled && (multiple || !sel)) onChoose(); return; }
          onKeyNav(e);
        }}
        onDoubleClick={(e) => { if (!onSource(e) && (multiple || !sel) && !disabled) onChoose(); }}>
        <span className={`pick-name ${disabled ? "disabled" : ""}`} aria-hidden="true">
          {row.name}{level && <span className="pick-sub"> {level}</span>}
          {v.prerequisites && <span className="pick-sub"> - Requires {v.prerequisites}</span>}
          {v.prerequisitesUnmet && <> <PrereqUnmetMark /></>}{v.selectionCost !== undefined && <span className="pick-sub"> - {v.selectionCost} pt{v.selectionCost === 1 ? "" : "s"}</span>}
        </span>
        {showDescription && <span className="pick-desc" aria-hidden="true">{v.shortDescription}</span>}
        <span className="pick-src" aria-hidden="true">
          {mastery && <span className="pick-mastery">{mastery}{hideSource ? "" : " · "}</span>}
          {!hideSource && (
            <span className={`pick-src-name ${multi ? "has-versions" : ""}`} title={multi ? `${row.versions.length} versions: choose a source` : undefined}>
              {v.sourceName !== undefined
                ? <>{v.sourceName}<EditionSuffix marks={marks} sourceName={v.sourceName} /></>
                : (listSlot ? null : <ElementSource id={v.id} />)}
            </span>
          )}
        </span>
      </button>
      {/* A1 / TV1 (phones): the ring on the trailing edge is a real button that chooses the row; the name only describes it. */}
      {phone && (
        // a multi-select mark is a check box to screen readers ("Choose Elvish, check box, checked"), a single choice's
        // ring a toggle button (WB-26)
        <button type="button" className={multiple ? "pick-mark is-check" : "pick-mark"} aria-label={`Choose ${row.name}`}
          role={multiple ? "checkbox" : undefined} aria-checked={multiple ? sel : undefined} aria-pressed={multiple ? undefined : sel} aria-disabled={disabled || undefined}
          title={v.disabledReason} onClick={() => { if ((multiple || !sel) && !disabled) onChoose(); }} />
      )}
      {versionColumn && (
        <span className="pick-ver">
          {multi && <VersionButton count={row.versions.length} rowName={row.name} open={menuOpen} onOpen={onOpenMenu} ref={verRef} />}
        </span>
      )}
      <ConvertedTag marks={marks} open={notesOpen} notesId={notesId} onToggle={onToggleNotes} />
      <EditionNotes marks={marks} id={notesId} open={notesOpen} className="pick-notes" />
    </li>
  );
}
