import { useEffect, useState } from "react";
import { playSound, type SettingsView, type SoundKind, type SoundName } from "../settingsApi";
import { useSave } from "../hooks/useSettings";
import { LineIcon } from "./icons";
import { ErrorRow, Row } from "./settingsControls";

const SOUNDS: SoundName[] = ["Chirp", "Tap", "Pop", "None"];

interface PickerProps {
  kind: SoundKind;
  value: SoundName;
  onPick: (sound: SoundName) => void;
}

function SoundPicker({ kind, value, onPick }: PickerProps) {
  const label = kind === "copy" ? "Copy sound" : "Paste sound";
  return (
    <Row label={label}>
      <span className="sound-picker">
        <select
          aria-label={label}
          value={value}
          onChange={(e) => onPick(e.target.value as SoundName)}
        >
          {SOUNDS.map((s) => (
            <option key={s}>{s}</option>
          ))}
        </select>
        <button
          type="button"
          className="play-button"
          aria-label={`Play ${kind} sound`}
          onClick={() => playSound(kind).catch(console.error)}
        >
          <LineIcon name="play" size={14} />
        </button>
      </span>
    </Row>
  );
}

export function SoundSettings({ settings }: { settings: SettingsView }) {
  const { error, save } = useSave();
  // Follows the pointer; saved when it is let go.
  const [volume, setVolume] = useState(settings.volume);
  useEffect(() => setVolume(settings.volume), [settings.volume]);
  const saveVolume = () => {
    if (volume !== settings.volume) void save({ volume });
  };

  const pick = async (kind: SoundKind, sound: SoundName) => {
    const saved = await save(kind === "copy" ? { copySound: sound } : { pasteSound: sound });
    if (saved) await playSound(kind).catch(console.error);
  };

  return (
    <section className="group">
      <SoundPicker
        kind="copy"
        value={settings.copySound}
        onPick={(sound) => void pick("copy", sound)}
      />
      <SoundPicker
        kind="paste"
        value={settings.pasteSound}
        onPick={(sound) => void pick("paste", sound)}
      />
      <Row label="Volume">
        <input
          type="range"
          aria-label="Sound volume"
          min="0"
          max="100"
          value={volume}
          onChange={(e) => setVolume(Number(e.target.value))}
          onPointerUp={saveVolume}
          onKeyUp={saveVolume}
          onBlur={saveVolume}
        />
      </Row>
      <ErrorRow error={error} />
      <div className="group-note">No copy sound while capture is paused.</div>
    </section>
  );
}
