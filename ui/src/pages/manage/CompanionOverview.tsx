import type { CompanionState } from "../../api/contract";
import { Portrait } from "../../components/Portrait";
import { companionHp } from "../play/companionPlay";

export function CompanionOverview({c}: {c: CompanionState}) {
  const stats = [
    ["Armor Class", c.armorClassNote ?? c.armorClass],
    ["Hit Points", c.hpNote ?? `${companionHp(c)} / ${Math.max(0,c.hp)}`],
    ["Speed", `${c.speed} ft`],
    ["Initiative", c.initiative >= 0 ? `+${c.initiative}` : c.initiative],
  ];
  return <div className="cmp-overview">
    <div className="cmp-identity"><Portrait src={c.portrait} name={c.name || "Companion"} className="cmp-portrait" />
      <div><h2>{c.name || "Companion"}</h2><p>{c.build || "Choose a creature to see its statistics."}</p>{c.granted && <span className="ap-tag">Feature granted</span>}</div>
    </div>
    <div className="cmp-stat-grid">{stats.map(([label,value]) => <div key={label} className="cmp-stat"><span>{label}</span><strong>{value}</strong></div>)}</div>
  </div>;
}
