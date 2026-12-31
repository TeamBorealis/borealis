import { useState } from "react";
import { Button, Modal, TextField } from "../../components";
import { useCharacter } from "../../state/CharacterContext";
import { errorMessage } from "../../state/useAsync";

/**
 * Rename the two storage containers (GitHub #126), opened from an item's details beside the Store
 * buttons. A refusal (an empty, overlong or repeated name) is shown in the form, which stays open
 * so the name can be fixed; `onDone` runs after a save or on Cancel.
 */
export function StorageNamesForm({ names, onDone }: { names: readonly [string, string]; onDone: () => void }) {
  const { mutate } = useCharacter();
  const [first, setFirst] = useState(names[0]);
  const [second, setSecond] = useState(names[1]);
  const [error, setError] = useState<string | null>(null);
  const save = async () => {
    const next = await mutate(async (api, id) => {
      try {
        return await api.setStorageNames({ characterId: id, names: [first, second] });
      } catch (e) { setError(errorMessage(e)); throw e; }
    });
    if (next) onDone();
  };
  return (
    <Modal title="Storage names" onClose={onDone}
      footer={<><Button onClick={onDone}>Cancel</Button><Button variant="primary" onClick={() => void save()}>Save</Button></>}>
      <div className="stack">
        <TextField label="Storage 1" value={first} maxLength={60} onChange={(e) => setFirst(e.target.value)} />
        <TextField label="Storage 2" value={second} maxLength={60} onChange={(e) => setSecond(e.target.value)} />
        {error && <p className="error-text" role="alert">{error}</p>}
      </div>
    </Modal>
  );
}
