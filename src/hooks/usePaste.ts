import { useCallback, useEffect, useRef, useState } from "react";
import {
  accessibilityStatus,
  pasteItems,
  returnToPreviousApp,
  type AccessibilityStatus,
} from "../api";
import { commandKey } from "../platform";

/** How long the inline "copied" notice stays before focus goes back. */
const NOTICE_MS = 1500;

export interface Notice {
  text: string;
  /** Offer to turn on automatic paste (macOS, permission missing). */
  offerPermission: boolean;
}

/** Pasting, the "copied" notice and the Accessibility permission. */
export function usePaste(onActionError: (message: string | null) => void) {
  const [notice, setNotice] = useState<Notice | null>(null);
  const [perm, setPerm] = useState<AccessibilityStatus | null>(null);
  const [showPermission, setShowPermission] = useState(false);
  // After a paste that hid the window but could not paste, the notice waits
  // here until the next time the window is shown.
  const pendingNotice = useRef<Notice | null>(null);
  // Pending "return to the previous app" after an inline notice.
  const returnTimer = useRef<number | null>(null);
  const pasting = useRef(false);

  const checkPermission = useCallback(async () => {
    try {
      const s = await accessibilityStatus();
      setPerm(s);
      setShowPermission(s.applies && !s.trusted && !s.asked);
    } catch (err) {
      console.error(err);
    }
  }, []);

  const cancelReturn = useCallback(() => {
    if (returnTimer.current !== null) {
      window.clearTimeout(returnTimer.current);
      returnTimer.current = null;
    }
  }, []);

  const paste = useCallback(
    async (ids: string[], plain = false) => {
      if (pasting.current) return;
      pasting.current = true;
      cancelReturn();
      onActionError(null);
      setNotice(null);
      const text = `Copied. Press ${commandKey("V")} to paste.`;
      const blocked = `Copied, but macOS blocked the paste. Press esc, then ${commandKey("V")}.`;
      try {
        const out = await pasteItems(ids, plain);
        if (out.outcome !== "copiedOnly") return;
        if (out.reason === "notTrusted" && perm?.applies) {
          // Stays until the user acts: it is easy to miss and can be fixed.
          setNotice({ text: blocked, offerPermission: true });
        } else if (out.reason === "notTrusted" || out.reason === "noTarget") {
          // The window is still open: say so now, then give focus back.
          setNotice({ text, offerPermission: false });
          returnTimer.current = window.setTimeout(() => {
            returnTimer.current = null;
            returnToPreviousApp().catch((err) => onActionError(String(err)));
          }, NOTICE_MS);
        } else {
          // The window was hidden before the paste failed.
          const several = "Could not finish pasting the selected items.";
          pendingNotice.current = { text: ids.length > 1 ? several : text, offerPermission: false };
        }
      } catch (err) {
        // The item is gone or the clipboard failed; the window stays open.
        onActionError(String(err));
      } finally {
        pasting.current = false;
      }
    },
    [perm, cancelReturn, onActionError],
  );

  /** Closes the window and puts the app it was opened from in front again. */
  const returnNow = useCallback(() => {
    cancelReturn();
    setNotice(null);
    returnToPreviousApp().catch((err) => onActionError(String(err)));
  }, [cancelReturn, onActionError]);

  /** Call each time the window is shown. */
  const windowShown = useCallback(() => {
    cancelReturn();
    setNotice(pendingNotice.current);
    pendingNotice.current = null;
    void checkPermission();
  }, [cancelReturn, checkPermission]);

  /** Opens the explainer, and keeps the window open to read it. */
  const explainPermission = useCallback(() => {
    cancelReturn();
    setNotice(null);
    setShowPermission(true);
  }, [cancelReturn]);

  const permissionAnswered = useCallback(() => {
    setShowPermission(false);
    void checkPermission();
  }, [checkPermission]);

  useEffect(() => {
    void checkPermission();
    // Whatever took the focus, perhaps Magpie's other window, keeps it.
    window.addEventListener("blur", cancelReturn);
    return () => {
      window.removeEventListener("blur", cancelReturn);
      cancelReturn();
    };
  }, [checkPermission, cancelReturn]);

  return {
    paste,
    notice,
    permissionAsked: !!perm?.asked,
    showPermission,
    explainPermission,
    permissionAnswered,
    cancelReturn,
    returnNow,
    windowShown,
  };
}

export type Paste = ReturnType<typeof usePaste>;
