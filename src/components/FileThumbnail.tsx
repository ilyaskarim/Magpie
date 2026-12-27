import type { ReactNode } from "react";
import { fileThumbnail, type ThumbnailSize } from "../api";
import { useWhenVisible } from "../hooks/useWhenVisible";

interface Props {
  itemId: string;
  /** Which of the item's files. */
  index: number;
  /** Changes each time the window is shown: the file may be gone by then. */
  visits: number;
  size?: ThumbnailSize;
  /** Shown until there is a picture, and if there is none. */
  fallback?: ReactNode;
}

function missingText(why: "deleted" | "offline", short: boolean): string {
  if (why === "offline") return "Not connected";
  return short ? "Deleted" : "Original deleted";
}

/** A picture of a copied file: the photo, a video frame, a page or its icon. */
export function FileThumbnail({ itemId, index, visits, size = "row", fallback }: Props) {
  const { ref, value } = useWhenVisible(`${itemId}/${index}/${size}/${visits}`, () =>
    fileThumbnail(itemId, index, size),
  );
  return (
    <div ref={ref} className={size === "row" ? "file-thumb" : "file-thumb large"}>
      {value?.url ? (
        <img
          className={value.isIcon ? "is-icon" : undefined}
          src={value.url}
          alt=""
          draggable={false}
        />
      ) : (
        fallback
      )}
      {value?.missing && <small className="missing">{missingText(value.missing, size === "row")}</small>}
    </div>
  );
}
