import { useState } from "react";
import { Icon } from "../../components";
import { Popover } from "../builder/Popover";
import { pickCount, type Facet, type FacetId, type FacetPicks } from "./itemFacets";

/**
 * "Filters" / "Filters: 2 on" (GitHub #143): a checklist of what the list's items differ in (armor type, weapon group, rarity,
 * attunement). Nothing ticked keeps everything. Hidden while the list has nothing to choose between.
 */
export function FacetFilterButton({ facets, picks, onChange }: { facets: readonly Facet[]; picks: FacetPicks; onChange: (p: FacetPicks) => void }) {
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  if (facets.length === 0) return null;
  const on = pickCount(picks);
  const toggle = (id: FacetId, value: string, tick: boolean) => {
    const kept = (picks[id] ?? []).filter((v) => v !== value);
    onChange({ ...picks, [id]: tick ? [...kept, value] : kept });
  };
  return (
    <span className="eq-facets">
      <button type="button" className={`pick-fsrc${on > 0 ? " on" : ""}`} aria-expanded={!!anchor} onClick={(e) => setAnchor(anchor ? null : e.currentTarget)}>
        <span>{on > 0 ? `Filters: ${on} on` : "Filters"}</span><Icon name="caret" />
      </button>
      {anchor && (
        <Popover anchor={anchor} align="start" onClose={() => setAnchor(null)} className="pick-fmenu eq-fmenu">
          <div role="dialog" aria-label="Filters">
            {facets.map((f) => (
              <div key={f.id} role="group" aria-label={f.title}>
                <div className="eq-fhead" aria-hidden="true">{f.title}</div>
                {f.values.map((v) => (
                  <label key={v} className="pick-fopt">
                    <input type="checkbox" checked={picks[f.id]?.includes(v) ?? false} onChange={(e) => toggle(f.id, v, e.target.checked)} />
                    <span>{v}</span>
                  </label>
                ))}
              </div>
            ))}
            <button type="button" className="pick-fmanage" disabled={on === 0} onClick={() => onChange({})}>Clear all</button>
          </div>
        </Popover>
      )}
    </span>
  );
}
