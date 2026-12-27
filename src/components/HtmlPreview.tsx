import { createElement, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { itemHtml } from "../api";

/** Copied tag → the element shown for it. Anything else shows only its text. */
const ALLOWED = new Map([
  ...[
    "b", "i", "u", "s", "sub", "sup", "p", "div", "br", "hr", "blockquote", "pre", "code",
    "ul", "ol", "li", "h1", "h2", "h3", "h4", "h5", "h6",
    "table", "tbody", "thead", "tr", "td", "th",
  ].map((tag) => [tag, tag] as const),
  ["strong", "b"],
  ["em", "i"],
  ["del", "s"],
]);

/** Dropped together with everything inside. */
const HIDDEN = new Set([
  "script", "style", "head", "title", "template", "noscript", "iframe", "object", "svg",
  "math", "select", "textarea", "video", "audio", "canvas",
]);

/** Elements that may not contain text, not even white space, in React. */
const NO_TEXT = new Set(["table", "tbody", "thead", "tr"]);

const MAX_CHARS = 1_000;
const MAX_NODES = 300;
const MAX_DEPTH = 20;

/**
 * Rebuilds copied HTML as React elements: only the tags in `ALLOWED`, never
 * an attribute, so no scripts, styles, links or remote images survive. Null
 * if there is no text to see.
 */
function rebuild(html: string): ReactNode[] | null {
  // A parsed document is inert: nothing in it runs or loads.
  const body = new DOMParser().parseFromString(html, "text/html").body;
  let chars = MAX_CHARS;
  let nodes = MAX_NODES;
  let blank = true;

  const convert = (parent: Node, depth: number, within: string): ReactNode[] => {
    const out: ReactNode[] = [];
    for (const node of parent.childNodes) {
      if (chars <= 0 || --nodes <= 0) break;
      if (node.nodeType === Node.TEXT_NODE) {
        const text = (node.textContent ?? "").slice(0, chars);
        if (NO_TEXT.has(within)) continue;
        chars -= text.length;
        if (text.trim()) blank = false;
        out.push(text);
      } else if (node instanceof Element && depth < MAX_DEPTH) {
        const name = node.localName;
        if (HIDDEN.has(name)) continue;
        const tag = ALLOWED.get(name);
        if (tag === "br" || tag === "hr") {
          out.push(createElement(tag, { key: nodes }));
          continue;
        }
        const key = nodes;
        const children = convert(node, depth + 1, tag ?? within);
        if (tag) out.push(createElement(tag, { key }, ...children));
        else out.push(...children);
      }
    }
    return out;
  };
  const content = convert(body, 0, "body");
  return blank ? null : content;
}

/** The formatted look of an HTML item; its plain label until that is loaded. */
export function HtmlPreview({ id, label }: { id: string; label: string }) {
  const [html, setHtml] = useState<string | null>(null);
  const ref = useRef<HTMLDivElement>(null);

  // Loaded only once the card scrolls into view. An item's HTML never changes.
  useEffect(() => {
    if (!ref.current) return;
    let cancelled = false;
    const observer = new IntersectionObserver((entries) => {
      if (!entries.some((e) => e.isIntersecting)) return;
      observer.disconnect();
      itemHtml(id)
        .then((h) => {
          if (!cancelled) setHtml(h);
        })
        .catch(console.error);
    });
    observer.observe(ref.current);
    return () => {
      cancelled = true;
      observer.disconnect();
    };
  }, [id]);

  const content = useMemo(() => (html ? rebuild(html) : null), [html]);
  return (
    <div ref={ref} className="html-preview">
      {content ?? label}
    </div>
  );
}
