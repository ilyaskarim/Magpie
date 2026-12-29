import { expect, test } from "@playwright/test";
import { calls, fire, open, press } from "./backend";

for (const label of ["preview", "main"] as const) {
  test(`an item with a time limit shows in ${label} how long it has left`, async ({ page }) => {
    await page.clock.install();
    await open(page, label);
    await expect(page.locator(".expiry")).toHaveCount(0);
    await page.evaluate(() => (window as any).setExpiry("1", Date.now() + 5 * 60_000 - 1_000));
    const left = page.locator("#item-1 .expiry");
    await expect(left).toHaveText("Deletes in 4 min");
    await expect(page.locator(".expiry")).toHaveCount(1);
    // It fits, also next to the buttons of the selected item.
    await expect(page.locator("#item-1")).toHaveAttribute("aria-selected", "true");
    expect(await left.evaluate((e) => e.scrollWidth <= e.clientWidth || e.clientWidth === 0)).toBe(true);
    await expect(left).toBeInViewport({ ratio: 1 });
    // Without a refresh from the backend.
    await page.clock.runFor(60_000);
    await expect(left).toHaveText("Deletes in 3 min");
    await page.clock.runFor(3 * 60_000);
    await expect(left).toHaveText("Deletes in under 1 min");
    await page.evaluate(() => (window as any).setExpiry("1", null));
    await expect(left).toHaveCount(0);
  });
}

test("the large preview shows the time limit too", async ({ page }) => {
  await open(page, "preview");
  await page.evaluate(() => (window as any).setExpiry("1", Date.now() + 30_000));
  await press(page, "Space");
  await expect(page.locator(".large-preview .expiry")).toHaveText("Deletes in under 1 min");
});

test("what happens to passwords can be chosen", async ({ page }) => {
  await open(page, "main");
  await fire(page, "window-shown", "settings");
  const choice = page.getByRole("combobox", { name: "Passwords and keys" });
  await expect(choice).toHaveValue("after1Min");
  await expect(choice.locator("option")).toHaveText([
    "Delete after 1 minute",
    "Delete after 5 minutes",
    "Delete after 10 minutes",
    "Delete after 30 minutes",
    "Never save",
    "Keep like everything else",
  ]);
  await choice.selectOption("Never save");
  expect(await calls(page, "update_settings")).toEqual([{ patch: { secrets: "never" } }]);
  await expect(choice).toHaveValue("never");
});
