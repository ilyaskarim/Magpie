import type { ItemSummary } from "../api";
import { commandKey } from "../platform";
import { relativeTime } from "../time";
import { Expiry } from "./Expiry";
import { FileThumbnail } from "./FileThumbnail";
import { LinkText, Swatch } from "./FlavoredText";
import { Highlight } from "./Highlight";
import { HtmlPreview } from "./HtmlPreview";
import { LineIcon, PinIcon } from "./icons";
import { ItemActions } from "./ItemActions";
import { optionId, type ItemProps } from "./items";
import { Processing } from "./Processing";

interface ContentProps {
  item: ItemSummary;
  query: string;
  visits: number;
}

function CardContent({ item, query, visits }: ContentProps) {
  if (item.flavor === "link") return <LinkText item={item} query={query} />;
  if (item.flavor === "color") {
    return (
      <div className="card-color">
        <Swatch color={item.preview} />
        <span>{item.preview}</span>
      </div>
    );
  }
  switch (item.kind) {
    case "image":
      return item.imageUrl ? (
        <img src={item.imageUrl} alt={item.preview} loading="lazy" draggable={false} />
      ) : (
        <div className="card-text">{item.preview}</div>
      );
    case "files":
      if (item.fileCount === 1) {
        return (
          <div className="card-file">
            <FileThumbnail itemId={item.id} index={0} visits={visits} size="card" fallback={<LineIcon name="file" size={28} />} />
            <span>{item.fileNames[0]}</span>
          </div>
        );
      }
      return (
        <ul className="card-files">
          {item.fileNames.map((name, i) => (
            <li key={i}>
              <FileThumbnail itemId={item.id} index={i} visits={visits} fallback={<LineIcon name="file" />} />
              <span>{name}</span>
              {i === item.fileNames.length - 1 && item.fileCount > i + 1 && (
                <small>+{item.fileCount - i - 1} more</small>
              )}
            </li>
          ))}
        </ul>
      );
    case "html":
      // While searching, the plain label can show what matched.
      if (!query.trim()) {
        return (
          <div className="card-text">
            <HtmlPreview id={item.id} label={item.preview} />
          </div>
        );
      }
      break;
  }
  return (
    <div className="card-text">
      <Highlight text={item.preview} query={query} />
    </div>
  );
}

/** One item in the preview panel. */
export function PreviewCard({ item, selected, showActions, number, query, now, visits, onPaste, onPin }: ItemProps) {
  return (
    <div
      id={optionId(item.id)}
      className={selected ? "card selected" : "card"}
      role="option"
      aria-selected={selected}
      onMouseDown={(e) => e.preventDefault()} // keep focus in the search box
      onClick={onPaste}
    >
      <div className="card-content">
        {item.name && (
          <b className="item-name">
            <Highlight text={item.name} query={query} />
          </b>
        )}
        <CardContent item={item} query={query} visits={visits} />
      </div>
      <Expiry at={item.expiresAt} />
      <div className="card-footer">
        <span className="card-meta">
          {item.sourceApp && <b>{item.sourceApp}</b>}
          <span>{relativeTime(item.lastCopiedAt, now)}</span>
        </span>
        {item.processing && <Processing />}
        {number && <kbd className="number">{commandKey(String(number))}</kbd>}
        {item.pinned && <PinIcon label="Pinned" />}
        {showActions && <ItemActions pinned={item.pinned} onPaste={onPaste} onPin={onPin} />}
      </div>
    </div>
  );
}
