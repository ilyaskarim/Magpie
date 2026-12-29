import { useEffect, useRef } from "react";
import { moves } from "../motion";
import { commandKey } from "../platform";
import { relativeTime } from "../time";
import { Expiry } from "./Expiry";
import { FileThumbnail } from "./FileThumbnail";
import { Swatch } from "./FlavoredText";
import { Highlight } from "./Highlight";
import { PinIcon } from "./icons";
import { ItemActions } from "./ItemActions";
import { optionId, type ItemProps } from "./items";
import { Processing } from "./Processing";

interface Props extends ItemProps {
  /** The item the keys move from; kept in view. */
  current: boolean;
  /** Changes when the selection must be scrolled into view again. */
  resets: number;
}

/** One row of the list; the selected one shows more text and its actions. */
export function ListItem({ item, selected, current, showActions, number, resets, query, now, visits, onPaste, onPin, onEdit, onLists }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const lastReset = useRef(-1);
  useEffect(() => {
    const glide = resets === lastReset.current && moves();
    lastReset.current = resets;
    if (!current) return;
    ref.current?.scrollIntoView({ block: "nearest", behavior: glide ? "smooth" : "instant" });
  }, [current, resets]);

  const when = relativeTime(item.lastCopiedAt, now);
  return (
    <div
      id={optionId(item.id)}
      ref={ref}
      className={selected ? "row selected" : "row"}
      role="option"
      aria-selected={selected}
      onMouseDown={(e) => e.preventDefault()} // keep focus in the search box
      onClick={onPaste}
    >
      <div className="row-main">
        <div className="row-text">
          {item.name && (
            <b className="item-name">
              <Highlight text={item.name} query={query} />
            </b>
          )}
          <span className="row-label">
            <Highlight text={item.preview} query={query} />
          </span>
          <span className="row-meta">
            {item.sourceApp ? `${item.sourceApp}, ${when}` : when}
          </span>
          <Expiry at={item.expiresAt} />
        </div>
        {item.imageUrl && item.kind === "image" && (
          <img src={item.imageUrl} alt="" loading="lazy" draggable={false} />
        )}
        {item.flavor === "color" && <Swatch color={item.preview} />}
        {item.kind === "files" && <FileThumbnail itemId={item.id} index={0} visits={visits} />}
        {item.processing && <Processing />}
        {number && <kbd className="number">{commandKey(String(number))}</kbd>}
        {item.pinned && <PinIcon label="Pinned" />}
      </div>
      {showActions && <ItemActions pinned={item.pinned} onPaste={onPaste} onPin={onPin} onEdit={onEdit} onLists={onLists} />}
    </div>
  );
}
