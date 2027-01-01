import {useState} from "react";
import type {CompanionPatch,CompanionPlay,CompanionSpell,CompanionState} from "../../api/types/character";
import {Button,Modal} from "../../components";
import {Expander} from "../../components/controls";
import {companionCastChoices} from "./companionCasting";
import {D20Button,PressButton} from "./rolls/RollButton";
import {ElementDescription} from "./PlaySplit";

function SpellRow({spell,play,blocked,patch,onDetails}:{spell:CompanionSpell;play:CompanionPlay;blocked:boolean;patch:(p:CompanionPatch)=>void;onDetails:()=>void}) {
  const choices=companionCastChoices(spell,play);
  const key=(c:typeof choices[number])=>JSON.stringify([c.resourceId??null,c.castLevel]);
  const [selected,setSelected]=useState("");
  const preferred=choices.find(c=>key(c)===selected)??(choices.length===1?choices[0]:undefined);
  const cast=(c:typeof choices[number])=>patch({castSpell:{spellId:c.spellId,resourceId:c.resourceId,castLevel:c.castLevel}});
  return <li className="cmp-feature"><button type="button" className="v5-row" onClick={onDetails}><strong>{spell.name}</strong> · Level {spell.level}{spell.concentration?" · Concentration":""}</button>
    <div className="v5-inline">
      {choices.length>1&&<select aria-label={`Casting method for ${spell.name}`} value={preferred?key(preferred):""} onChange={e=>setSelected(e.target.value)}><option value="">Choose casting method</option>{choices.map(c=><option key={key(c)} value={key(c)}>{c.label}</option>)}</select>}
      {choices.length===1&&<span className="v5-note">{choices[0]!.label}</span>}
      <PressButton icon={false} disabled={blocked||!choices.length} label={`Cast ${spell.name}`} menuLabel={`Cast ${spell.name}`} items={choices.map(c=>({label:c.label,run:()=>cast(c)}))} onTap={open=>preferred?cast(preferred):open()}>Cast</PressButton>
      {!choices.length&&<span className="v5-note">No available casting method</span>}
    </div></li>;
}
export function CompanionSpellPanel({play,companion,blocked,patch}:{play:CompanionPlay;companion:CompanionState;blocked:boolean;patch:(p:CompanionPatch)=>void}) {
  const [details,setDetails]=useState<string|null>(null);
  const spells=play.spells??[];
  if(!spells.length)return null;
  return <Expander title="Spells">
    <div className="v5-inline">
      {play.spellSaveDc!=null&&<span>Save DC {play.spellSaveDc}</span>}
      {play.spellAttackBonus!=null&&<D20Button what={`${companion.name} spell attack`} modifier={play.spellAttackBonus} prefix="Spell attack"/>}
    </div>
    {play.concentration&&<div className="v5-inline"><span>Concentrating on {spells.find(s=>s.id===play.concentration)?.name??play.concentration}</span><Button small disabled={blocked} onClick={()=>patch({play:{...play,concentration:null}})}>End Concentration</Button></div>}
    <ul className="v5-list">{spells.map(s=><SpellRow key={s.id} spell={s} play={play} blocked={blocked} patch={patch} onDetails={()=>setDetails(s.id)}/>)}</ul>
    {details&&<Modal title={spells.find(s=>s.id===details)?.name??"Spell"} onClose={()=>setDetails(null)}><ElementDescription elementId={details}/></Modal>}
  </Expander>;
}
