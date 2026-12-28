import { type ReactNode, useEffect, useState } from "react";
import { useNavigate, useSearchParams } from "react-router";
import type { HomebrewDraftView, HomebrewElementSummary, HomebrewForm, HomebrewKindDescriptor, Ruleset } from "../../../api/contract";
import { useToast } from "../../../components";
import { useApi } from "../../../state/ApiContext";
import { errorMessage } from "../../../state/useAsync";
import { spellcastingChild } from "../caster/SpellcastingTab";
import { withChildLevel } from "../class/children";
import type { ChildEditing } from "../class/ChildDialog";
import { editionOf } from "../editions";
import type { StartFrom } from "../NewElementFlyout";
import { noteStatus } from "../statusNote";
import { FindDialog, type Going } from "./FindDialog";
import "./find.css";
import { type ActionId, isRulePlace, type Place, ruleStart } from "./places";
import { fieldOf, type FindTarget, showWhenThere } from "./target";
import { useFinder } from "./useFinder";
import { type Choice, choicesIn } from "./where";

/** The address of a home page command the search leads to (`/homebrew?show=exportPack`). */
export const SHOW_PARAM = "show";
/** The address that opens a pack at a place (`?find=<place>&q=<typed words>`). */
export const FIND_PARAM = "find";
export const FIND_QUERY_PARAM = "q";

const LEVELS_FIELD = "levels";
/** Stand-ins for a spellcasting field that is not shown: the button that adds spellcasting, else the section. */
const CASTER_PARTS = [".hb-caster-empty button", ".hb-caster"];
const START_OF: Partial<Record<ActionId, StartFrom>> = { copyExisting: "copy", template: "template", override: "override" };
export const HOME_ACTIONS: ReadonlySet<ActionId> = new Set(["exportPack", "importPack", "newPack", "sendToDevice"]);
/** What to show for a command of the open element. */
const SHOWN: Partial<Record<ActionId, string>> = {
  expert: ".hb-expert", duplicate: '.hb-commands [aria-label="Duplicate"]', problems: ".hb-problems", dataView: "#hb-tab-data",
};

export interface FindHost {
  kinds: readonly HomebrewKindDescriptor[];
  form: HomebrewForm | null;
  rows: readonly HomebrewElementSummary[];
  packId: string;
  /** The pack's only edition, for an element that names none. */
  edition: Ruleset | null;
  /** Leaves SPELL LISTS and shows the editor; false when the user stays. */
  toEditor: () => Promise<boolean>;
  setTab: (id: string) => void;
  /** Opens a saved element; its form, or null when the user stopped it. */
  openElement: (row: HomebrewElementSummary) => Promise<HomebrewForm | null>;
  show: (view: HomebrewDraftView) => Promise<void>;
  newChild: ChildEditing["newChild"];
  /** Opens New element, out of SPELL LISTS first; nothing when the user stays there. */
  newElement: (kindId: string | null, start?: StartFrom) => Promise<void>;
  spellLists: () => void;
  tryIt: () => void;
  keys: () => void;
}

export interface Find {
  open: () => void;
  dialog: ReactNode;
  /** Where the editor is being taken. */
  finding: { target: FindTarget | null; done: () => void };
}

/** The creator's search in a pack: its dialog, and the way to what was chosen (the element, sub-tab, feature window, then
 * the field or a new rule). */
export function useFind(host: FindHost): Find {
  const api = useApi();
  const nav = useNavigate();
  const toast = useToast();
  const [params, setParams] = useSearchParams();
  const [on, setOn] = useState(false);
  const [asking, setAsking] = useState<{ place: Place; query: string } | null>(null);
  const [target, setTarget] = useState<FindTarget | null>(null);
  const wanted = params.get(FIND_PARAM);
  const { finder, error } = useFinder(on || wanted !== null, host.kinds);
  const editionFor = (form: HomebrewForm) => editionOf(form) ?? host.edition;
  const kindOf = (id: string) => host.kinds.find((k) => k.id === id) ?? null;
  const close = () => { setOn(false); setAsking(null); };
  const done = () => setTarget(null);

  // A field is shown once its sub-tab (and feature window) is up; a rule starts itself when its list is up, and is given
  // up when none comes.
  useEffect(() => {
    if (!target) return undefined;
    return showWhenThere(() => (target.rule ? null : fieldOf(target)), (found) => {
      if (!found) noteStatus(target.rule ? "This rule can't be added here." : "This part is not shown with the element's current choices.");
      done();
    });
  }, [target]);

  const toChoice = async (form: HomebrewForm, place: Place, choice: Choice, query: string) => {
    if (!(await host.toEditor())) return;
    host.setTab(choice.spot.tab);
    let owner = choice.childKey ?? "";
    if (choice.make) {
      const { part, level } = choice.make;
      const key = await host.newChild(part.id, level === undefined ? undefined : (f, k) => withChildLevel(f, LEVELS_FIELD, k, level));
      if (!key) return;
      owner = key;
    }
    if (choice.spot.caster) owner = form.children[spellcastingChild(form)]?.key ?? "";
    if (isRulePlace(place)) { setTarget({ owner, field: choice.spot.field, rule: ruleStart(place, query, editionFor(form)) }); return; }
    // a field made by the class stands in the LEVELS tab under its own name
    const field = place.group === "kind" ? choice.spot.field : place.key;
    setTarget({ owner, field, orElse: choice.spot.caster ? CASTER_PARTS : [`[data-field="${field}"]`] });
  };

  /** Goes on in the element just opened: straight there, or "Where?" when it has more than one place for it. */
  const onIn = async (form: HomebrewForm, place: Place, query: string) => {
    const kind = kindOf(form.kind);
    const choices = kind ? choicesIn(form, kind, place, host.kinds, editionOf(form)) : [];
    if (choices.length === 1) { await toChoice(form, place, choices[0]!, query); return; }
    // asking again would only offer the same element
    if (choices.length === 0) { noteStatus(`${place.title} is not shown in this element (its edition or its choices leave it out).`); return; }
    setAsking({ place, query });
    setOn(true);
  };

  const act = async (id: ActionId) => {
    const start = START_OF[id];
    if (start) { await host.newElement(null, start); return; }
    if (HOME_ACTIONS.has(id)) { nav(`/homebrew?${SHOW_PARAM}=${id}`); return; }
    if (id === "spellLists") { host.spellLists(); return; }
    if (id === "keys") { host.keys(); return; }
    if (!host.form) { toast.push("Open an element first.", "info"); return; }
    if (!(await host.toEditor())) return;
    if (id === "tryIt") { host.tryIt(); return; }
    if (id === "dataView") host.setTab("data");
    const selector = SHOWN[id];
    if (selector) setTarget({ owner: "", field: "", orElse: [selector] });
  };

  const go = async (going: Going) => {
    close();
    setTarget(null);
    try {
      if (going.to === "action") await act(going.place.key as ActionId);
      else if (going.to === "newKind") await host.newElement(going.place.key);
      else if (going.to === "choice") { if (host.form) await toChoice(host.form, going.place, going.choice, going.query); }
      else if (going.to === "element") {
        const form = (await host.toEditor()) ? await host.openElement(going.row) : null;
        if (form) await onIn(form, going.place, going.query);
      } else if (await host.toEditor()) {
        const view = await api.homebrewNewDraft({ packId: host.packId, kind: going.kindId });
        await host.show(view);
        await onIn(view.form, going.place, going.query);
      }
    } catch (e) { toast.push(errorMessage(e), "error"); }
  };

  // The home page's search lands here with ?find=<place>&q=<typed words>: on to "Where?", or straight to a new element.
  useEffect(() => {
    if (wanted === null || !finder) return;
    const place = finder.places.get(wanted);
    const query = params.get(FIND_QUERY_PARAM) ?? "";
    setParams({}, { replace: true });
    if (!place) return;
    if (place.group === "action") void go({ to: "action", place });
    else if (place.group === "kind" && kindOf(place.key)?.group !== "child") void go({ to: "newKind", place });
    else { setAsking({ place, query }); setOn(true); }
  }, [wanted, finder]); // eslint-disable-line react-hooks/exhaustive-deps

  return {
    open: () => { setAsking(null); setOn(true); },
    dialog: on ? <FindDialog key={asking?.place.id ?? ""} finder={finder} error={error} kinds={host.kinds} form={host.form} rows={host.rows} edition={host.edition} asking={asking} onGo={(g) => void go(g)} onClose={close} /> : null,
    finding: { target, done },
  };
}
