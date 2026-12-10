import { useState } from "react";
import { Button, Modal } from "../../../components";

/** Longest layout name (§8). */
export const LAYOUT_NAME_MAX = 80;

/** "Save as": the name of the new layout, "<name> (edited)" by default for a built-in (§11.1). */
export function defaultSaveAsName(name: string, builtin: boolean): string {
  return builtin ? `${name} (edited)` : `${name} copy`;
}

export function NameDialog({ initial, onDone }: { initial: string; onDone(name: string | null): void }) {
  const [name, setName] = useState(initial);
  const ok = name.trim().length > 0;
  const submit = () => { if (ok) onDone(name.trim().slice(0, LAYOUT_NAME_MAX)); };
  return (
    <Modal title="Save layout as" onClose={() => onDone(null)}
      footer={<>
        <Button onClick={() => onDone(null)}>Cancel</Button>
        <Button variant="primary" disabled={!ok} onClick={submit}>Save</Button>
      </>}>
      <label className="le-f">
        <span>Name</span>
        <input type="text" value={name} maxLength={LAYOUT_NAME_MAX} data-autofocus autoFocus
          onChange={(e) => setName(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") submit(); }} />
      </label>
      <p className="le-help">Saved to My layouts. The layout in use does not change until you set it as the default.</p>
    </Modal>
  );
}
