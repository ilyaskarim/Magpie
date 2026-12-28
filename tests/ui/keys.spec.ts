import { expect, test, type Page } from "@playwright/test";
import { calls, open, press, selected } from "./backend";

/** Presses a key and says whether Magpie left it to the search box. */
async function leftToSearchBox(page: Page, key: string): Promise<boolean> {
  await page.evaluate(() =>
    window.addEventListener("keydown", (e) => {
      if (e.key === "Backspace") (window as any).left = !e.defaultPrevented;
    }),
  );
  await press(page, key);
  return page.evaluate(() => (window as any).left);
}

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
  await press(page, "Meta+Delete");
  expect(await calls(page, "delete_items")).toEqual([{ ids: ["7"] }]);
});

for (const label of ["preview", "main"] as const) {
  test(`command and backspace clears the search in ${label}, and deletes nothing`, async ({ page }) => {
    await open(page, label);
    const box = page.locator(".search");
    await page.keyboard.type("release notes");
    await expect(page.locator("[role=option]")).toHaveCount(1);
    // Also what is after the cursor.
    await press(page, "ArrowLeft", "ArrowLeft", "Meta+Backspace");
    await expect(box).toHaveValue("");
    await expect(box).toBeFocused();
    await expect(page.locator("[role=option]")).toHaveCount(7);
    expect(await calls(page, "delete_items")).toEqual([]);
    // What ⌘Z does on a Mac.
    await page.evaluate(() => document.execCommand("undo"));
    await expect(box).toHaveValue("release notes");
  });
}

test("option and backspace is left to the search box, which removes a word on a Mac", async ({ page }) => {
  await page.keyboard.type("release notes");
  expect(await leftToSearchBox(page, "Alt+Backspace")).toBe(true);
  expect(await calls(page, "delete_items")).toEqual([]);
});

test.describe("on Windows", () => {
  test.use({ userAgent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome" });

  test("control and backspace is left to the search box, which removes a word", async ({ page }) => {
    await page.keyboard.type("release notes");
    expect(await leftToSearchBox(page, "Control+Backspace")).toBe(true);
    expect(await calls(page, "delete_items")).toEqual([]);
  });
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
