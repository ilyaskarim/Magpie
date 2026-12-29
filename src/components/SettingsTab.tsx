import type { SettingsView } from "../settingsApi";
import { useSave } from "../hooks/useSettings";
import { ClearHistory } from "./ClearHistory";
import { IgnoredApps } from "./IgnoredApps";
import { LimitSettings } from "./LimitSettings";
import { SecretSettings } from "./SecretSettings";
import { ErrorRow, Row, Switch } from "./settingsControls";
import { ShortcutField } from "./ShortcutField";
import { SoundSettings } from "./SoundSettings";

/** Every setting; each takes effect as soon as it is changed. */
export function SettingsTab({ settings }: { settings: SettingsView | null }) {
  const { error, save } = useSave();
  return (
    <>
      <h1 className="settings-title">Settings</h1>
      {settings && (
        <div className="settings-scroll">
          <section className="group">
            <ShortcutField
              name="Preview shortcut"
              setting="shortcut"
              label={settings.shortcutLabel}
              problem={settings.shortcutProblem}
            />
            {settings.offersStack && (
              <ShortcutField
                name="Paste Stack shortcut"
                setting="stackShortcut"
                label={settings.stackShortcutLabel}
                problem={settings.stackShortcutProblem}
                onTurnOff={settings.stackShortcut ? () => void save({ stackShortcut: "" }) : undefined}
              />
            )}
            <Row label="Open at login">
              <Switch
                label="Open at login"
                on={settings.launchAtLogin}
                onChange={(launchAtLogin) => void save({ launchAtLogin })}
              />
            </Row>
            <Row label="Capture what I copy">
              <Switch
                label="Capture what I copy"
                on={!settings.paused}
                onChange={(capture) => void save({ paused: !capture })}
              />
            </Row>
            <Row label="Always paste as plain text">
              <Switch
                label="Always paste as plain text"
                on={settings.plainText}
                onChange={(plainText) => void save({ plainText })}
              />
            </Row>
            <Row label="Animations">
              <Switch
                label="Animations"
                on={settings.animations}
                onChange={(animations) => void save({ animations })}
              />
            </Row>
            <ErrorRow error={error} />
          </section>
          <SoundSettings settings={settings} />
          <LimitSettings settings={settings} />
          <SecretSettings settings={settings} />
          <ClearHistory />
          <IgnoredApps apps={settings.ignoredApps} />
        </div>
      )}
    </>
  );
}
