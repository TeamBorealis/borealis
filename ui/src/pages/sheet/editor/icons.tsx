/** The editor's small line icons (16 px grid, drawn in the text colour; decorative, the controls carry the names). */
import type { ReactNode } from "react";

function Svg({ children }: { children: ReactNode }) {
  return <svg className="le-i" viewBox="0 0 16 16" aria-hidden="true" focusable="false">{children}</svg>;
}

const line = { stroke: "currentColor", fill: "none" } as const;

export const PlusIcon = () => <Svg><path d="M8 3v10M3 8h10" {...line} strokeWidth="1.6" /></Svg>;
export const UndoIcon = () => <Svg><path d="M5.5 3.5 2.5 6.5l3 3M2.5 6.5H10a3.5 3.5 0 0 1 0 7H7" {...line} strokeWidth="1.5" /></Svg>;
export const RedoIcon = () => <Svg><path d="m10.5 3.5 3 3-3 3M13.5 6.5H6a3.5 3.5 0 0 0 0 7h3" {...line} strokeWidth="1.5" /></Svg>;
export const CheckIcon = () => <Svg><path d="m3 8.5 3 3 7-7" {...line} strokeWidth="1.7" /></Svg>;
export const BinIcon = () => <Svg><path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.7 8.5h5.6l.7-8.5M7 7v4M9 7v4" {...line} strokeWidth="1.3" /></Svg>;
export const SearchIcon = () => <Svg><circle cx="7" cy="7" r="4.2" {...line} strokeWidth="1.4" /><path d="m10.2 10.2 3.3 3.3" {...line} strokeWidth="1.4" /></Svg>;
export const ContinuesIcon = () => <Svg><path d="M4 3v5.5a2 2 0 0 0 2 2h6M9.5 8 12 10.5 9.5 13" {...line} strokeWidth="1.4" /></Svg>;
export const DotsIcon = () => (
  <Svg><circle cx="3.5" cy="8" r="1.3" fill="currentColor" /><circle cx="8" cy="8" r="1.3" fill="currentColor" /><circle cx="12.5" cy="8" r="1.3" fill="currentColor" /></Svg>
);
