import { expect, test } from "@playwright/test";
import { calls, fire, open, press } from "./backend";

for (const label of ["preview", "main", "stack"] as const) {
  test(`${label} says once that it can be shown`, async ({ page }) => {
    await open(page, label);
    await expect.poll(() => calls(page, "window_ready")).toHaveLength(1);
  });
}

test("the page listens before it says so", async ({ page }) => {
  await open(page, "preview");
  const order = await page.evaluate(() =>
    (window as any).calls.map(([name, args]: any) => (name === "plugin:event|listen" ? args.event : name)),
  );
  expect(order.indexOf("window-shown")).toBeGreaterThanOrEqual(0);
  expect(order.indexOf("window-shown")).toBeLessThan(order.indexOf("window_ready"));
});

test("an idle window goes, but not with an unsaved edit", async ({ page }) => {
  await open(page, "preview");
  await press(page, "Meta+e");
  await page.locator(".editor textarea").fill("Draft");
  await fire(page, "window-idle");
  expect(await calls(page, "release_window")).toHaveLength(0);
  await page.locator(".editor textarea").press("Escape");
  await expect(page.locator(".editor")).toHaveCount(0);
  await fire(page, "window-idle");
  expect(await calls(page, "release_window")).toHaveLength(1);
});
