import { useEffect } from "preact/hooks";
import { chooseTheme, followTheme, theme, type ThemeChoice } from "../client/theme.ts";
import { useHydrated, useValue } from "./hooks.ts";

interface Props {
  /** Each control on the page needs its own radio group. */
  name: string;
  legend: string;
  options: [ThemeChoice, string][];
}

/** A one-of choice as a segment track, as in Writer. Without script the OS decides, and CSS hides
 * the control. */
export default function ThemeSelector({ name, legend, options }: Props) {
  const hydrated = useHydrated();
  const choice = useValue(theme);
  useEffect(followTheme, []);
  const selected = hydrated ? choice : "auto";
  return (
    <fieldset class="theme-control segments" data-theme-select>
      <legend class="visually-hidden">{legend}</legend>
      {options.map(([value, label]) => (
        <label key={value}>
          <input
            type="radio"
            name={name}
            value={value}
            checked={value === selected}
            onChange={() => chooseTheme(value)}
          />
          <span>{label}</span>
        </label>
      ))}
    </fieldset>
  );
}
