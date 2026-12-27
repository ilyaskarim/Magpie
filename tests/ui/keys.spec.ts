import { expect, test } from "@playwright/test";
import { calls, open, press, selected } from "./backend";

test.beforeEach(({ page }) => open(page, "preview"));

test("shift and arrows select several, which paste together", async ({ page }) => {
  await press(page, "ArrowRight", "Shift+ArrowRight", "Shift+ArrowRight");
  expect(await selected(page)).toEqual(["2", "3", "4"]);
  await press(page, "Shift+ArrowLeft", "Enter", "Shift+Enter");
  expect(await calls(page, "paste_items")).toEqual([
    { ids: ["2", "3"], plain: false },
    { ids: ["2", "3"], plain: true },
  ]);
  await press(page, "ArrowLeft");
  expect(await selected(page)).toEqual(["2"]);
});

test("the selection turns around at its start", async ({ page }) => {
  await press(page, "ArrowRight", "ArrowRight", "Shift+ArrowLeft", "Shift+ArrowRight", "Shift+ArrowRight");
  expect(await selected(page)).toEqual(["3", "4"]);
});

test("backspace deletes, and undo brings everything back", async ({ page }) => {
  const options = page.locator("[role=option]");
  await press(page, "ArrowRight", "Shift+ArrowRight", "Backspace");
  await expect(options).toHaveCount(5);
  expect(await selected(page)).toEqual(["4"]);
  await expect(page.getByText("Deleted 2 items. ⌘Z to undo.")).toBeVisible();
  await press(page, "Delete");
  await expect(options).toHaveCount(4);
  await press(page, "Meta+z");
  await expect(options).toHaveCount(5);
  await press(page, "Meta+z");
  await expect(options).toHaveCount(7);
  await expect.poll(() => selected(page)).toEqual(["2"]);
  await expect(page.locator("#item-2")).toBeInViewport({ ratio: 1 });
});

test("backspace edits the search and, held down, never deletes", async ({ page }) => {
  await page.keyboard.type("ca");
  await press(page, "Backspace", "Backspace");
  await expect(page.locator(".search")).toHaveValue("");
  await page.keyboard.down("Shift"); // any key, so that the next is no repeat of it
  await page.keyboard.up("Shift");
  await page.evaluate(() =>
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Backspace", repeat: true, bubbles: true })),
  );
  expect(await calls(page, "delete_items")).toEqual([]);
  await page.keyboard.type("caf");
  await expect(page.locator("[role=option]")).toHaveCount(1);
  await press(page, "Meta+Backspace");
  expect(await calls(page, "delete_items")).toEqual([{ ids: ["7"] }]);
});

test("command and a number pastes that item", async ({ page }) => {
  await page.keyboard.down("Meta");
  await expect(page.locator(".number")).toHaveText(["⌘1", "⌘2", "⌘3", "⌘4", "⌘5", "⌘6", "⌘7"]);
  await press(page, "Digit3", "Shift+Digit3");
  await page.keyboard.up("Meta");
  await expect(page.locator(".number")).toHaveCount(0);
  expect(await calls(page, "paste_items")).toEqual([
    { ids: ["3"], plain: false },
    { ids: ["3"], plain: true },
  ]);
});
