interface Props {
  pinned: boolean;
  onPaste: () => void;
  onPin: () => void;
  /** Only where there is room. */
  onEdit?: () => void;
  onLists?: () => void;
}

/** The buttons on the selected item. */
export function ItemActions({ pinned, onPaste, onPin, onEdit, onLists }: Props) {
  return (
    // A click here must not also count as a click on the item, which pastes.
    <div className="item-actions" onClick={(e) => e.stopPropagation()}>
      <button type="button" className="pill primary" tabIndex={-1} onClick={onPaste}>
        Paste ↵
      </button>
      <button type="button" className="pill" tabIndex={-1} onClick={onPin}>
        {pinned ? "Unpin" : "Pin"}
      </button>
      {onEdit && (
        <button type="button" className="pill" tabIndex={-1} onClick={onEdit}>
          Edit
        </button>
      )}
      {onLists && (
        <button type="button" className="pill" tabIndex={-1} onClick={onLists}>
          Lists
        </button>
      )}
    </div>
  );
}
