import { createElement, useMemo, type ReactNode } from "react";
import { itemHtml } from "../api";
import { useWhenVisible } from "../hooks/useWhenVisible";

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

/** For a card, and for the large preview. */
const CARD = { chars: 1_000, nodes: 300 };
const FULL = { chars: 50_000, nodes: 10_000 };
const MAX_DEPTH = 20;

/**
 * Rebuilds copied HTML as React elements: only the tags in `ALLOWED`, never
 * an attribute, so no scripts, styles, links or remote images survive. Null
 * if there is no text to see.
 */
function rebuild(html: string, limits: typeof CARD): ReactNode[] | null {
  // A parsed document is inert: nothing in it runs or loads.
  const body = new DOMParser().parseFromString(html, "text/html").body;
  let { chars, nodes } = limits;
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

interface Props {
  id: string;
  label: string;
  /** As much of it as is loaded, not just the start. */
  full?: boolean;
}

/** The formatted look of an HTML item; its plain label until that is loaded. */
export function HtmlPreview({ id, label, full = false }: Props) {
  // An item's HTML never changes, so it is loaded once.
  const { ref, value: html } = useWhenVisible(id, () => itemHtml(id));

  const content = useMemo(() => (html ? rebuild(html, full ? FULL : CARD) : null), [html, full]);
  return (
    <div ref={ref} className="html-preview">
      {content ?? label}
    </div>
  );
}
