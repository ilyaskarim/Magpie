import { itemText, type ItemSummary } from "../api";
import { useWhenVisible } from "../hooks/useWhenVisible";
import { relativeTime } from "../time";
import { FileThumbnail } from "./FileThumbnail";
import { Swatch } from "./FlavoredText";
import { HtmlPreview } from "./HtmlPreview";
import { LineIcon } from "./icons";

/** The item's whole text; its label until that is loaded. */
function FullText({ item }: { item: ItemSummary }) {
  const { ref, value } = useWhenVisible(item.id, () => itemText(item.id));
  return (
    <div ref={ref} className="large-text">
      {value ?? item.preview}
    </div>
  );
}

function LargeContent({ item }: { item: ItemSummary }) {
  if (item.flavor === "color") {
    return (
      <div className="large-color">
        <Swatch color={item.preview} />
        <span>{item.preview}</span>
      </div>
    );
  }
  switch (item.kind) {
    case "image":
      return item.imageUrl ? (
        <img src={item.imageUrl} alt={item.preview} draggable={false} />
      ) : (
        <FullText item={item} />
      );
    case "files":
      return (
        <div className="large-files">
          {item.fileNames.map((name, i) => (
            <figure key={i}>
              <FileThumbnail
                itemId={item.id}
                index={i}
                size={item.fileCount === 1 ? "full" : "card"}
                fallback={<LineIcon name="file" size={48} />}
              />
              <figcaption>{name}</figcaption>
            </figure>
          ))}
        </div>
      );
    case "html":
      return (
        <div className="large-text formatted">
          <HtmlPreview id={item.id} label={item.preview} full />
        </div>
      );
    default:
      return <FullText item={item} />;
  }
}

/** The selected item, large, above the cards. */
export function LargePreview({ item, now }: { item: ItemSummary; now: number }) {
  const shown = item.fileNames.length;
  return (
    <section className="large-preview" aria-label="Large preview">
      <div className="large-content">
        <LargeContent item={item} />
      </div>
      <footer>
        {item.sourceApp && <b>{item.sourceApp}</b>}
        <span>{relativeTime(item.lastCopiedAt, now)}</span>
        {item.kind === "image" && <span>{item.preview}</span>}
        {item.fileCount > shown && <span>+{item.fileCount - shown} more files</span>}
      </footer>
    </section>
  );
}
