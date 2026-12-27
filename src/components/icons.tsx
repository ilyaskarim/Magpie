const BIRD =
  "M3 8.5 6.5 7A4 4 0 0 1 14 7.5c0 .8.3 1.4 1 2L22 19l-6.5-3.5A6.5 6.5 0 0 1 6.5 10zM10.2 6.2a1 1 0 1 0 0 2 1 1 0 0 0 0-2z";
const PIN =
  "M10.5 1.5 14.5 5.5 13.1 6.2 10.9 8.4 10.9 11.6 9.5 13 6.6 10.1 2.7 14 2 13.3 5.9 9.4 3 6.5 4.4 5.1 7.6 5.1 9.8 2.9z";

const LINES = {
  chevron: "M4.5 6.5 8 10l3.5-3.5",
  plus: "M8 3v10M3 8h10",
  check: "M3.5 8.5l3 3 6-7",
  close: "M4 4l8 8M12 4l-8 8",
  filter: "M2 4h12M4.5 8h7M7 12h2",
  file: "M4 2h5l3.5 3.5V14H4zM9 2v3.5h3.5",
  history: "M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM8 5v3.2l2.2 1.3",
  pause: "M5.5 3.5v9M10.5 3.5v9",
  play: "M5 3l8 5-8 5z",
  settings: "M2 5h6M12 5h2M2 11h2M8 11h6M10 3v4M6 9v4",
};

export function LineIcon({ name, size = 16 }: { name: keyof typeof LINES; size?: number }) {
  return (
    <svg className="line-icon" aria-hidden="true" width={size} height={size} viewBox="0 0 16 16">
      <path d={LINES[name]} />
    </svg>
  );
}

export function BirdIcon() {
  return (
    <svg className="bird-icon" aria-hidden="true" width="24" height="24" viewBox="0 0 24 24">
      <path d={BIRD} fillRule="evenodd" />
    </svg>
  );
}

/** Decorative unless it has a `label`. */
export function PinIcon({ label }: { label?: string }) {
  const meaning = label ? { role: "img", "aria-label": label } : { "aria-hidden": true };
  return (
    <svg className="pin-icon" {...meaning} width="13" height="13" viewBox="0 0 16 16">
      <path d={PIN} fill="currentColor" />
    </svg>
  );
}
