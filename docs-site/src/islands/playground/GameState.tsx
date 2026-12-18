import type { ConditionControl, ConditionValues } from "../../client/protocol.ts";
import type { Runner } from "./runner.ts";

type ConditionValue = ConditionValues[string];

// A level runs from nothing to full, like a stat bar.
const levelMax = 100;

interface Props {
  legend: string;
  runner: Runner;
}

/** The game's side of a run: the text its values read as, and a value for each condition. */
export function GameState({ legend, runner }: Props) {
  const { fields, values, conditions, conditionValues } = runner;
  if (fields.length === 0 && conditions.length === 0) return null;
  return (
    <fieldset class="playground-conditions">
      <legend>{legend}</legend>
      {/* A new value reads from the next line the scene shows. The fields are known from Load and
          lead, so the conditions a run adds come after them and move nothing. */}
      {fields.map((name) => (
        <ValueField
          key={name}
          name={name}
          value={values[name] ?? ""}
          fill={(value) => runner.fill(name, value)}
        />
      ))}
      {conditions.map((control) => (
        <ConditionField
          key={control.name}
          control={control}
          value={conditionValues[control.name]}
          set={(value) => runner.setCondition(control.name, value)}
        />
      ))}
    </fieldset>
  );
}

interface ValueFieldProps {
  name: string;
  value: string;
  fill: (value: string) => void;
}

function ValueField({ name, value, fill }: ValueFieldProps) {
  return (
    <label class="playground-value">
      <code>{name}</code>
      <input
        type="text"
        value={value}
        spellcheck={false}
        autocomplete="off"
        onInput={(event) => fill(event.currentTarget.value)}
      />
    </label>
  );
}

interface ConditionFieldProps {
  control: ConditionControl;
  value: ConditionValue | undefined;
  set: (value: ConditionValue) => void;
}

function ConditionField({ control, value, set }: ConditionFieldProps) {
  switch (control.control) {
    case "toggle":
      return <Toggle name={control.name} checked={value === true} set={set} />;
    case "level":
      return <Level stat={control.stat} level={levelOf(value)} set={set} />;
  }
}

/** A level not yet set, or left from when the condition was a yes or no, starts empty. */
function levelOf(value: ConditionValue | undefined): number {
  return typeof value === "number" ? value : 0;
}

interface ToggleProps {
  name: string;
  checked: boolean;
  set: (yes: boolean) => void;
}

function Toggle({ name, checked, set }: ToggleProps) {
  return (
    <label>
      <input
        type="checkbox"
        checked={checked}
        onChange={(event) => set(event.currentTarget.checked)}
      />
      <code>{name}</code>
    </label>
  );
}

interface LevelProps {
  stat: string;
  level: number;
  set: (level: number) => void;
}

function Level({ stat, level, set }: LevelProps) {
  return (
    <label class="playground-level">
      <code>{stat}</code>
      <span>
        <input
          type="range"
          min={0}
          max={levelMax}
          value={level}
          onInput={(event) => set(event.currentTarget.valueAsNumber)}
        />
        {/* The slider speaks its own value; this shows it. */}
        <output aria-hidden="true">{level}</output>
      </span>
    </label>
  );
}
