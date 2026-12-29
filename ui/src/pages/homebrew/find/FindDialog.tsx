import { type KeyboardEvent, type ReactNode, useEffect, useId, useRef, useState } from "react";
import type { HomebrewElementSummary, HomebrewForm, HomebrewKindDescriptor, Ruleset } from "../../../api/contract";
import { Button, Dialog, Icon, SearchInput } from "../../../components";
import { LINKS, openLink } from "../../../lib/links";
import { useApi } from "../../../state/ApiContext";
import { editionOf } from "../editions";
import { memberOf, type Place } from "./places";
import type { Finder } from "./useFinder";
import { type Choice, choicesIn, elementsFor, kindsFor, pathOf } from "./where";
import "./find.css";

const MOST_RESULTS = 8;
const EXAMPLES = ["Use Wisdom for Nature", "Resistance to fire", "Extra spells for a subclass"] as const;

/** Where a chosen place leads: in the open element, in another element of the pack, or in a new one. */
export type Going =
  | { to: "action"; place: Place }
  | { to: "newKind"; place: Place }
  | { to: "choice"; place: Place; choice: Choice; query: string }
  | { to: "element"; place: Place; row: HomebrewElementSummary; query: string }
  | { to: "new"; place: Place; kindId: string; query: string };

export interface FindDialogProps {
  finder: Finder | null;
  error: string | null;
  kinds: readonly HomebrewKindDescriptor[];
  /** The open element. */
  form: HomebrewForm | null;
  /** The pack's saved elements. */
  rows: readonly HomebrewElementSummary[];
  /** The pack's only edition; null when it has both. */
  edition?: Ruleset | null;
  /** Starts at "Where?" for a place already chosen. */
  asking?: { place: Place; query: string } | null;
  onGo: (going: Going) => void;
  /** Takes the chosen place as it is, without "Where?" (the home page: a pack is opened first). */
  onPlace?: (place: Place, query: string) => void;
  onClose: () => void;
}

interface Row { id: string; label: string; detail: string; go: () => void }

/** One list the arrow keys move through and Enter chooses from; the pointer works on it too. */
function useRows(rows: readonly Row[]) {
  const [at, setAt] = useState(0);
  const list = useRef<HTMLUListElement>(null);
  const current = Math.min(at, Math.max(0, rows.length - 1));
  const move = (to: number) => {
    setAt(to);
    list.current?.children[to]?.scrollIntoView?.({ block: "nearest" });
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.nativeEvent.isComposing || rows.length === 0) return;
    const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (step) { e.preventDefault(); move((current + step + rows.length) % rows.length); }
    if (e.key === "Enter") { e.preventDefault(); rows[current]?.go(); }
  };
  return { current, list, onKeyDown, reset: () => setAt(0) };
}

/** A place's name for what was typed: "bonus to stealth" finds "Stealth bonus", not any skill's. */
const nameFor = (p: Place, query: string): string => (p.group === "stat" ? memberOf(p, query)?.label ?? p.title : p.title);

/** The path to a place, from the element down, with the place itself last. */
function Path({ steps }: { steps: readonly string[] }): ReactNode {
  return <span className="hb-find-path">{steps.map((s, i) => <span key={`${i}-${s}`}>{i > 0 && <><span className="sr-only">, </span><Icon name="chevron" /></>}{s}</span>)}</span>;
}

/**
 * "Find in the creator": type what you want to do, in your own words. Each result shows the way there; choosing one opens
 * it. When the place can be in more than one part (a class's features), "Where?" asks which.
 */
export function FindDialog({ finder, error, kinds, form, rows, edition = null, asking = null, onGo, onPlace, onClose }: FindDialogProps) {
  const api = useApi();
  const listId = useId();
  const [query, setQuery] = useState(asking?.query ?? "");
  const [place, setPlace] = useState<Place | null>(asking?.place ?? null);
  /** "Where?" lists the pack's other elements instead of the open one's parts. */
  const [elsewhere, setElsewhere] = useState(false);
  const openKind = kinds.find((k) => k.id === form?.kind) ?? null;
  const openKinds = new Set(openKind ? [openKind.id, ...kinds.filter((k) => k.parentKinds.includes(openKind.id)).map((k) => k.id)] : []);
  const found = place || !finder ? [] : finder.find(query, openKinds).slice(0, MOST_RESULTS);

  const choices = (p: Place): Choice[] => (form && openKind ? choicesIn(form, openKind, p, kinds, editionOf(form)) : []);
  const choose = (p: Place) => {
    if (onPlace) { onPlace(p, query); return; }
    if (p.group === "action") { onGo({ to: "action", place: p }); return; }
    if (p.group === "kind" && kinds.find((k) => k.id === p.key)?.group !== "child") { onGo({ to: "newKind", place: p }); return; }
    const inOpen = choices(p);
    if (inOpen.length === 1) { onGo({ to: "choice", place: p, choice: inOpen[0]!, query }); return; }
    setPlace(p);
    setElsewhere(false);
  };

  const inOpen = place ? choices(place) : [];
  const showOpen = inOpen.length > 0 && !elsewhere;
  const whereRows = (p: Place): Row[] => (showOpen
    ? inOpen.map((c) => ({ id: c.id, label: c.label, detail: c.detail, go: () => onGo({ to: "choice", place: p, choice: c, query }) }))
    : [
      ...elementsFor(p, rows, kinds, edition).map((r) => ({ id: r.id, label: r.name, detail: kinds.find((k) => k.id === r.kind)?.label ?? r.elementType, go: () => onGo({ to: "element", place: p, row: r, query }) })),
      ...kindsFor(p, kinds, edition).map((k) => ({ id: `new:${k.id}`, label: `New ${k.label.toLowerCase()}`, detail: "New element", go: () => onGo({ to: "new", place: p, kindId: k.id, query }) })),
    ]);
  const items: Row[] = place ? whereRows(place) : found.map((p) => ({ id: p.id, label: nameFor(p, query), detail: "", go: () => choose(p) }));
  const keys = useRows(items);
  const optionId = (i: number) => `${listId}-${i}`;
  const back = () => { keys.reset(); if (elsewhere) setElsewhere(false); else setPlace(null); };
  const typed = query.trim() !== "";
  // each step takes the focus as it comes: the button that led to it is gone
  const body = useRef<HTMLDivElement>(null);
  const first = useRef(true);
  useEffect(() => {
    if (!first.current) body.current?.querySelector<HTMLElement>("[data-autofocus]")?.focus();
    first.current = false;
  }, [place, elsewhere]);

  const list = (label: string) => (
    <ul className="hb-find-list" role="listbox" id={listId} aria-label={label} ref={keys.list}
      {...(place ? { tabIndex: 0, "data-autofocus": "", onKeyDown: keys.onKeyDown, "aria-activedescendant": items.length > 0 ? optionId(keys.current) : undefined } : {})}>
      {items.map((r, i) => (
        <li key={r.id} id={optionId(i)} role="option" aria-selected={i === keys.current} className="hb-find-row" data-place={place ? undefined : r.id} onClick={r.go}>
          <span className="hb-find-name">{r.label}</span><span className="sr-only">: </span>
          {place ? <span className="hb-find-path">{r.detail}</span> : <Path steps={pathOf(found[i]!, kinds, openKind)} />}
        </li>
      ))}
    </ul>
  );
  return (
    <Dialog title={place ? "Where?" : "Find in the creator"} onClose={onClose} className="hb-find" wide
      footer={place
        ? <><Button onClick={back}>Back</Button>{showOpen && <Button onClick={() => { keys.reset(); setElsewhere(true); }}>In another element...</Button>}</>
        : <span className="hb-find-help">Didn&apos;t find it? <button type="button" className="hb-link" onClick={() => void openLink(api, LINKS.support)}>Ask on Discord</button></span>}>
      <div ref={body}>{place ? (
        <div key={elsewhere ? "elsewhere" : "open"}>
          {items.length > 0
            ? <><p className="hb-field-help">Choose where to put “{place.title}”.</p>{list("Where")}</>
            : <p className="pick-empty" role="status" tabIndex={-1} data-autofocus="">“{place.title}” belongs to the other edition, so no element of this pack has it.</p>}
        </div>
      ) : (
        <>
          <SearchInput label="What do you want to do?" value={query} onChange={(v) => { setQuery(v); keys.reset(); }} data-autofocus onKeyDown={keys.onKeyDown}
            role="combobox" aria-expanded={found.length > 0} aria-controls={listId} aria-autocomplete="list" aria-activedescendant={found.length > 0 ? optionId(keys.current) : undefined} />
          {error && <p className="hb-error-line" role="alert">{error}</p>}
          {!typed && (
            <p className="hb-field-help">Type it in your own words, for example{" "}
              {EXAMPLES.map((x, i) => <span key={x}>{i > 0 && (i === EXAMPLES.length - 1 ? " or " : ", ")}<button type="button" className="hb-link" onClick={() => setQuery(x)}>{x.toLowerCase()}</button></span>)}.
            </p>
          )}
          {typed && !finder && !error && <p className="pick-empty">The search is loading.</p>}
          {typed && finder && found.length === 0 && <p className="pick-empty" role="status">Nothing matches. Try other words, or fewer.</p>}
          {found.length > 0 && list("Results")}
        </>
      )}</div>
    </Dialog>
  );
}
