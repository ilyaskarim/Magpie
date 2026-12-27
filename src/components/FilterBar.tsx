import { useEffect, useRef, useState } from "react";
import { sourceApps } from "../api";
import { DATES, isFiltered, NO_FILTERS, TYPES, type Filters } from "../filters";
import type { Magpie } from "../hooks/useMagpie";

interface ChoiceProps<T extends string> {
  label: string;
  value: T | null;
  options: (readonly [T, string])[];
  onChoose: (value: T | null) => void;
}

function Choice<T extends string>({ label, value, options, onChoose }: ChoiceProps<T>) {
  return (
    <select
      aria-label={label}
      className={value === null ? undefined : "chosen"}
      value={value ?? ""}
      onChange={(e) => onChoose((e.target.value || null) as T | null)}
    >
      <option value="">{label}</option>
      {options.map(([option, name]) => (
        <option key={option} value={option}>
          {name}
        </option>
      ))}
    </select>
  );
}

/** Narrows the items down by type, app and date. */
export function FilterBar({ magpie }: { magpie: Magpie }) {
  const { history, focusSearch } = magpie;
  const { filters } = history;
  const [apps, setApps] = useState<string[]>([]);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    ref.current?.querySelector("select")?.focus();
    sourceApps().then(setApps).catch(console.error);
  }, []);

  const choose = (change: Partial<Filters>) => {
    history.setFilters({ ...filters, ...change });
    focusSearch(); // the keys go back to the items
  };

  return (
    <div className="filter-bar" ref={ref} role="group" aria-label="Filters">
      <Choice
        label="Any type"
        value={filters.type}
        options={TYPES}
        onChoose={(type) => choose({ type })}
      />
      <Choice
        label="Any app"
        value={filters.app}
        options={apps.map((app) => [app, app] as const)}
        onChoose={(app) => choose({ app })}
      />
      <Choice
        label="Any date"
        value={filters.date}
        options={DATES}
        onChoose={(date) => choose({ date })}
      />
      {isFiltered(filters) && (
        <button type="button" className="link" onClick={() => choose(NO_FILTERS)}>
          Clear
        </button>
      )}
    </div>
  );
}
