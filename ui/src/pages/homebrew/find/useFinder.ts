import { useEffect, useMemo, useState } from "react";
import type { HomebrewKindDescriptor } from "../../../api/contract";
import { useApi } from "../../../state/ApiContext";
import { useAsync } from "../../../state/useAsync";
import { buildPlaces, docsOf, favourOf, isRulePlace, type Phrases, type Place } from "./places";
import { buildIndex, search } from "./rank";
import { canReach } from "./where";

/** The players' words for every place, read only when a search opens. */
export const loadPhrases = (): Promise<Phrases> => import("./phrases.json").then((m) => m.default as Phrases);

export interface Finder {
  places: ReadonlyMap<string, Place>;
  /** The places that answer the typed words, best first. `openKinds`: the open element's kind and its parts. */
  find: (query: string, openKinds?: ReadonlySet<string>) => Place[];
}

const NOTHING_OPEN: ReadonlySet<string> = new Set();

export function makeFinder(places: readonly Place[], phrases: Phrases): Finder {
  const byId = new Map(places.map((p) => [p.id, p]));
  const index = buildIndex(docsOf(places, phrases));
  return {
    places: byId,
    find: (query, openKinds = NOTHING_OPEN) => search(index, query, (id) => favourOf(byId.get(id)!, openKinds)).map((h) => byId.get(h.id)!),
  };
}

/** The creator's search, made from its own catalogs; null until they are read. `rulesOnly`: the rules, statistics and
 * "how do I" answers alone (the Add rule window). */
export function useFinder(on: boolean, kinds: readonly HomebrewKindDescriptor[], rulesOnly = false): { finder: Finder | null; error: string | null } {
  const api = useApi();
  // read once, at the first opening
  const [wanted, setWanted] = useState(on);
  if (on && !wanted) setWanted(true);
  const read = useAsync(async () => {
    if (!wanted) return null;
    const [blocks, stats, phrases] = await Promise.all([api.homebrewBlockCatalog(), api.homebrewStatCatalog(), loadPhrases()]);
    return { blocks, stats, phrases };
  }, [api, wanted]);
  const { error, reload } = read;
  // a failed read is tried again at the next opening
  useEffect(() => { if (on && error) reload(); }, [on]); // eslint-disable-line react-hooks/exhaustive-deps
  const finder = useMemo(() => {
    if (!read.data || (!rulesOnly && kinds.length === 0)) return null;
    const places = buildPlaces(kinds, read.data.blocks, read.data.stats);
    return makeFinder(rulesOnly ? places.filter(isRulePlace) : places.filter((p) => canReach(p, kinds)), read.data.phrases);
  }, [read.data, kinds, rulesOnly]);
  return { finder, error };
}
