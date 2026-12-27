import { expect, test, type Page } from "@playwright/test";
import { calls, fire, open, press } from "./backend";

async function openSettings(page: Page, start = {}) {
  await open(page, "main", start);
  await fire(page, "window-shown", "settings");
  await page.getByRole("heading", { name: "Settings" }).waitFor();
}

test("clearing the history asks first", async ({ page }) => {
  await openSettings(page);
  await page.getByRole("button", { name: "Clear…" }).click();
  expect(await calls(page, "clear_history")).toHaveLength(0);
  await page.getByRole("button", { name: "Delete" }).click();
  await expect(page.getByText("Deleted 5 items.")).toBeVisible();
});

test("a lower limit is saved only with Enter", async ({ page }) => {
  await openSettings(page);
  const limit = page.getByLabel("Keep at most, items");
  await limit.fill("50");
  await limit.blur();
  await expect(page.getByText("Press Enter to save.")).toBeVisible();
  expect(await calls(page, "update_settings")).toEqual([]);
  await limit.focus();
  await press(page, "Enter");
  expect(await calls(page, "update_settings")).toEqual([{ patch: { maxItems: 50 } }]);
});

test("a shortcut that does not work says so", async ({ page }) => {
  const shortcutProblem = "⌘ ⇧ V is already used by another app.";
  await openSettings(page, { shortcutProblem });
  await expect(page.getByRole("alert")).toHaveText(shortcutProblem);
});

test("open at login follows the system when the window is shown again", async ({ page }) => {
  await openSettings(page);
  const login = page.getByRole("switch", { name: "Open at login" });
  await expect(login).toHaveAttribute("aria-checked", "false");
  await page.evaluate(() => ((window as any).settings.launchAtLogin = true));
  await fire(page, "window-shown", "settings");
  await expect(login).toHaveAttribute("aria-checked", "true");
});
