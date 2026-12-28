import { useEffect, useRef } from "react";
import { Icon } from "../../../components";
import { keysText } from "../KeysDialog";
import { matchCreatorKey, modalOpen } from "../keymap";
import "./find.css";

export const FIND_KEYS = "Ctrl+K";

/** The creator's search box: a press, or its key, opens "Find in the creator". */
export function FindButton({ onOpen, narrow = false }: { onOpen: () => void; narrow?: boolean }) {
  const open = useRef(onOpen);
  open.current = onOpen;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.isComposing || modalOpen() || matchCreatorKey(e)?.id !== "find") return;
      e.preventDefault();
      e.stopPropagation();
      open.current();
    };
    window.addEventListener("keydown", onKey, { capture: true });
    return () => window.removeEventListener("keydown", onKey, { capture: true });
  }, []);
  return (
    <button type="button" className="hb-find-btn" aria-label="Find in the creator" title={`Find where to do something (${keysText(FIND_KEYS)})`} onClick={onOpen}>
      <Icon name="search" />{narrow ? "Find" : <>What do you want to do?<kbd aria-hidden="true">{keysText(FIND_KEYS)}</kbd></>}
    </button>
  );
}
