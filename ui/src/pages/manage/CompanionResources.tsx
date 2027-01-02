import { useState } from "react";
import type { CompanionRecovery, CompanionResource } from "../../api/types/character";
import { Button, Modal, TextField } from "../../components";
import { MgSection } from "./Field";

const recoveryLabel: Record<CompanionRecovery,string> = {manual:"Manual",short_rest:"Short rest",long_rest:"Long rest",recharge:"Recharge d6"};

export function CompanionResources({resources,onChange,busy}: {resources: CompanionResource[]; onChange: (r:CompanionResource[])=>void; busy?:boolean}) {
  const [editing,setEditing] = useState<CompanionResource|null>(null);
  const [originalId,setOriginalId]=useState<string|null>(null);
  const add = () => {
    setOriginalId(null);
    setEditing({id:`resource-${crypto.randomUUID()}`,name:"",maximum:1,used:0,recovery:"manual"});
  };
  const valid = editing && editing.name.trim() && editing.id.trim() && editing.id.length<=60 && (!resources.some(r=>r.id===editing.id) || editing.id===originalId) && Number.isInteger(editing.maximum) && editing.maximum >= 1 && editing.maximum <= 9999 && (editing.slotLevel===undefined || !resources.some(r=>r.id!==editing.id && r.slotLevel===editing.slotLevel));
  return <MgSection title="Resources" sub="Configure companion-specific pools. Spend and recover them in Play.">
    <Button small disabled={busy || resources.length>=30} onClick={add}>Add Resource</Button>
    <ul className="atk-list" aria-label="Companion resource settings">{resources.map(r=><li key={r.id} className="atk">
      <div className="info"><h3>{r.name}{r.slotLevel!==undefined ? ` (Level ${r.slotLevel} slots)` : ""}</h3><p>{r.maximum-r.used}/{r.maximum} · {recoveryLabel[r.recovery]}</p></div>
      {r.source ? <span>Granted by content</span> : <span className="btns"><Button small disabled={busy} onClick={()=>{setOriginalId(r.id);setEditing(r);}}>Edit</Button><Button small disabled={busy} onClick={()=>onChange(resources.filter(x=>x.id!==r.id))}>Remove</Button></span>}
    </li>)}</ul>
    {editing && <Modal title="Companion Resource" onClose={()=>setEditing(null)} footer={<>
      <Button onClick={()=>setEditing(null)}>Cancel</Button>
      <Button variant="primary" disabled={!valid || busy} onClick={()=>{
        const next={...editing,name:editing.name.trim(),used:Math.min(editing.maximum,editing.used)};
        onChange(resources.some(r=>r.id===next.id)?resources.map(r=>r.id===next.id?next:r):[...resources,next]); setEditing(null);
      }}>Save Resource</Button></>}>
      <div className="stack">
        <TextField label="Resource ID" disabled={originalId!==null} maxLength={60} value={editing.id} onChange={e=>setEditing({...editing,id:e.target.value})}/>
        <TextField label="Resource name" maxLength={60} value={editing.name} onChange={e=>setEditing({...editing,name:e.target.value})}/>
        <TextField label="Maximum uses" type="number" min={1} max={9999} value={String(editing.maximum)} onChange={e=>setEditing({...editing,maximum:Number(e.target.value)})}/>
        <label>Pool type <select aria-label="Pool type" value={editing.slotLevel ?? ""} onChange={e=>setEditing({...editing,slotLevel:e.target.value?Number(e.target.value):undefined})}>
          <option value="">Points / uses / charges</option>{Array.from({length:9},(_,i)=><option key={i+1} value={i+1}>Level {i+1} spell slots</option>)}
        </select></label>
        <label>Recovery <select value={editing.recovery} onChange={e=>setEditing({...editing,recovery:e.target.value as CompanionRecovery})}>
          {Object.entries(recoveryLabel).map(([value,label])=><option key={value} value={value}>{label}</option>)}
        </select></label>
        {editing.recovery==="recharge" && <label>Recharge on <select value={editing.rechargeMin??5} onChange={e=>setEditing({...editing,rechargeMin:Number(e.target.value)})}>{[1,2,3,4,5,6].map(n=><option key={n} value={n}>{n}–6</option>)}</select></label>}
      </div>
    </Modal>}
  </MgSection>;
}
