import type { ItemSummary } from "../api";
import { Highlight } from "./Highlight";

/** "example.com" and the rest of a web address, without "https://www.". */
function splitLink(link: string): [string, string] {
  const [, site, rest] = /^https?:\/\/(?:www\.)?([^/?#]*)(.*)$/is.exec(link.trim()) ?? [];
  return [site ?? link, rest === "/" ? "" : (rest ?? "")];
}

/** A link with its site in front. Nothing is loaded from it. */
export function LinkText({ item, query }: { item: ItemSummary; query: string }) {
  const [site, rest] = splitLink(item.preview);
  return (
    <div className="card-link" title={item.preview}>
      <b>
        <Highlight text={site} query={query} />
      </b>
      <span>
        <Highlight text={rest} query={query} />
      </span>
    </div>
  );
}

/** The colour itself. The backend only calls real colour codes colours. */
export function Swatch({ color }: { color: string }) {
  return (
    <span className="swatch" aria-hidden="true">
      <span style={{ backgroundColor: color.trim() }} />
    </span>
  );
}
