import { useEffect, useRef, useState } from "react";

/**
 * Loads something once its element scrolls into view; null until then, or if
 * there is nothing. `load` runs again only when `key` changes.
 */
export function useWhenVisible<T>(key: string, load: () => Promise<T | null>) {
  const ref = useRef<HTMLDivElement>(null);
  const [value, setValue] = useState<T | null>(null);
  const loadRef = useRef(load);
  loadRef.current = load;

  useEffect(() => {
    if (!ref.current) return;
    let cancelled = false;
    const observer = new IntersectionObserver((entries) => {
      if (!entries.some((e) => e.isIntersecting)) return;
      observer.disconnect();
      loadRef
        .current()
        .then((v) => {
          if (!cancelled) setValue(v);
        })
        .catch(console.error);
    });
    observer.observe(ref.current);
    return () => {
      cancelled = true;
      observer.disconnect();
    };
  }, [key]);

  return { ref, value };
}
