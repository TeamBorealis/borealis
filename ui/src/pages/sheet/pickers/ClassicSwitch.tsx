import { ToggleSwitch } from "../../../components";
import "./pickers.css";

export interface ClassicSwitchProps {
  on: boolean;
  onChange(on: boolean): void;
  label?: string;
}

/** The app-wide Classic switch (§10.1), next to the layout picker. */
export function ClassicSwitch({ on, onChange, label = "Classic" }: ClassicSwitchProps) {
  return (
    <span className="sl-classic">
      <span className="sl-label" aria-hidden="true">{label}</span>
      <ToggleSwitch checked={on} onChange={onChange} label={label} />
    </span>
  );
}
