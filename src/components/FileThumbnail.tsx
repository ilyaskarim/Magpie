import type { ReactNode } from "react";
import { fileThumbnail } from "../api";
import { useWhenVisible } from "../hooks/useWhenVisible";

interface Props {
  itemId: string;
  /** Which of the item's files. */
  index: number;
  large?: boolean;
  /** Shown until there is a picture, and if there is none. */
  fallback?: ReactNode;
}

/** A picture of a copied file: the photo, a video frame, a page or its icon. */
export function FileThumbnail({ itemId, index, large = false, fallback }: Props) {
  const { ref, value } = useWhenVisible(`${itemId}/${index}/${large}`, () =>
    fileThumbnail(itemId, index, large),
  );
  return (
    <div ref={ref} className={large ? "file-thumb large" : "file-thumb"}>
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
