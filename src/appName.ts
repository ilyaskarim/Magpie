import { createContext, useContext } from "react";

/** The product name, defined once in `tauri.conf.json`. */
export const AppNameContext = createContext("");

export function useAppName(): string {
  return useContext(AppNameContext);
}
