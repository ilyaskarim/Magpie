import { useEffect, useRef } from "react";
import { moves } from "../motion";
import { relativeTime } from "../time";
import { FileThumbnail } from "./FileThumbnail";
import { Highlight } from "./Highlight";
import { PinIcon } from "./icons";
import { ItemActions } from "./ItemActions";
import { optionId, type ItemProps } from "./items";

interface Props extends ItemProps {
  /** Changes when the selection must be scrolled into view again. */
  resets: number;
}

/** One row of the list; the selected one shows more text and its actions. */
export function ListItem({ item, selected, resets, query, now, onPaste, onPin }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const lastReset = useRef(-1);
  useEffect(() => {
    const glide = resets === lastReset.current && moves();
    lastReset.current = resets;
    if (!selected) return;
    ref.current?.scrollIntoView({ block: "nearest", behavior: glide ? "smooth" : "instant" });
  }, [selected, resets]);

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
          <span className="row-label">
            <Highlight text={item.preview} query={query} />
          </span>
          <span className="row-meta">
            {item.sourceApp ? `${item.sourceApp}, ${when}` : when}
          </span>
        </div>
        {item.imageUrl && item.kind === "image" && (
          <img src={item.imageUrl} alt="" loading="lazy" draggable={false} />
        )}
        {item.kind === "files" && <FileThumbnail itemId={item.id} index={0} />}
        {item.pinned && <PinIcon label="Pinned" />}
      </div>
      {selected && <ItemActions pinned={item.pinned} onPaste={onPaste} onPin={onPin} />}
    </div>
  );
}
