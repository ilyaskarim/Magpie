import { useState } from "react";
import { fileThumbnail, fileVideo } from "../api";
import { useWhenVisible } from "../hooks/useWhenVisible";
import { FileThumbnail } from "./FileThumbnail";
import { LineIcon } from "./icons";

interface Props {
  itemId: string;
  /** Which of the item's files. */
  index: number;
  name: string;
  /** Changes each time the window is shown: the file may be gone by then. */
  visits: number;
  /** The item has no other files. */
  alone: boolean;
}

/** One copied file in the large preview: a player for videos, else a picture. */
export function LargeFile({ itemId, index, name, visits, alone }: Props) {
  const size = alone ? "full" : "card";
  // The address of a video that turned out not to play.
  const [broken, setBroken] = useState<string | null>(null);
  const { ref, value } = useWhenVisible(`${itemId}/${index}/${visits}`, async () => {
    const url = await fileVideo(itemId, index);
    return url && { url, poster: (await fileThumbnail(itemId, index, size))?.url ?? undefined };
  });
  return (
    <figure ref={ref}>
      {value && value.url !== broken ? (
        <video
          src={value.url}
          poster={value.poster}
          controls
          controlsList="nofullscreen"
          disablePictureInPicture
          playsInline
          preload="metadata"
          aria-label={name}
          onError={() => setBroken(value.url)}
        />
      ) : (
        <FileThumbnail
          itemId={itemId}
          index={index}
          visits={visits}
          size={size}
          fallback={<LineIcon name="file" size={48} />}
        />
      )}
      <figcaption>{name}</figcaption>
    </figure>
  );
}
