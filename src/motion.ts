/** Mirrors the setting onto the page, where the styles and `moves` read it. */
export function setAnimations(on: boolean) {
  document.documentElement.toggleAttribute("data-animations", on);
}

/** Whether things may move: the setting is on and the system does not ask for less motion. */
export function moves(): boolean {
  return (
    document.documentElement.hasAttribute("data-animations") &&
    !window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}
