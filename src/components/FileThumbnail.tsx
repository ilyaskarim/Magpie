import type { ReactNode } from "react";
import { fileThumbnail, type ThumbnailSize } from "../api";
import { useWhenVisible } from "../hooks/useWhenVisible";

interface Props {
  itemId: string;
  /** Which of the item's files. */
  index: number;
  size?: ThumbnailSize;
  /** Shown until there is a picture, and if there is none. */
  fallback?: ReactNode;
}

/** A picture of a copied file: the photo, a video frame, a page or its icon. */
export function FileThumbnail({ itemId, index, size = "row", fallback }: Props) {
  const { ref, value } = useWhenVisible(`${itemId}/${index}/${size}`, () =>
    fileThumbnail(itemId, index, size),
  );
  return (
    <div ref={ref} className={size === "row" ? "file-thumb" : "file-thumb large"}>
      {value ? (
        <img
          className={value.isIcon ? "is-icon" : undefined}
          src={value.url}
          alt=""
          draggable={false}
        />
      ) : (
        fallback
      )}
    </div>
  );
}
