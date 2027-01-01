import { useState } from "react";
import type { CompanionRecovery, CompanionResource } from "../../api/types/character";
import { Button, Modal, TextField } from "../../components";
import { MgSection } from "./Field";

const recoveryLabel: Record<CompanionRecovery,string> = {manual:"Manual",short_rest:"Short rest",long_rest:"Long rest"};

export function CompanionResources({resources,onChange,busy}: {resources: CompanionResource[]; onChange: (r:CompanionResource[])=>void; busy?:boolean}) {
  const [editing,setEditing] = useState<CompanionResource|null>(null);
  const add = () => {
    let n = 1; while (resources.some(r=>r.id===`resource-${n}`)) n++;
    setEditing({id:`resource-${n}`,name:"",maximum:1,used:0,recovery:"manual"});
  };
  const valid = editing && editing.name.trim() && Number.isInteger(editing.maximum) && editing.maximum >= 1 && editing.maximum <= 9999;
  return <MgSection title="Resources" sub="Configure companion-specific pools. Spend and recover them in Play.">
    <Button small disabled={busy || resources.length>=30} onClick={add}>Add Resource</Button>
    <ul className="atk-list" aria-label="Companion resource settings">{resources.map(r=><li key={r.id} className="atk">
      <div className="info"><h3>{r.name}</h3><p>{r.maximum-r.used}/{r.maximum} · {recoveryLabel[r.recovery]}</p></div>
      <span className="btns"><Button small disabled={busy} onClick={()=>setEditing(r)}>Edit</Button><Button small disabled={busy} onClick={()=>onChange(resources.filter(x=>x.id!==r.id))}>Remove</Button></span>
    </li>)}</ul>
    {editing && <Modal title="Companion Resource" onClose={()=>setEditing(null)} footer={<>
      <Button onClick={()=>setEditing(null)}>Cancel</Button>
      <Button variant="primary" disabled={!valid || busy} onClick={()=>{
        const next={...editing,name:editing.name.trim(),used:Math.min(editing.maximum,editing.used)};
        onChange(resources.some(r=>r.id===next.id)?resources.map(r=>r.id===next.id?next:r):[...resources,next]); setEditing(null);
      }}>Save Resource</Button></>}>
      <div className="stack">
        <TextField label="Resource name" maxLength={60} value={editing.name} onChange={e=>setEditing({...editing,name:e.target.value})}/>
        <TextField label="Maximum uses" type="number" min={1} max={9999} value={String(editing.maximum)} onChange={e=>setEditing({...editing,maximum:Number(e.target.value)})}/>
        <label>Recovery <select value={editing.recovery} onChange={e=>setEditing({...editing,recovery:e.target.value as CompanionRecovery})}>
          {Object.entries(recoveryLabel).map(([value,label])=><option key={value} value={value}>{label}</option>)}
        </select></label>
      </div>
    </Modal>}
  </MgSection>;
}
