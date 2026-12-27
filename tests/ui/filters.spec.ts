import { expect, test } from "@playwright/test";
import { calls, fire, open, press, selected } from "./backend";

for (const label of ["preview", "main"] as const) {
  test(`filters narrow down ${label}`, async ({ page }) => {
    await open(page, label);
    const options = page.locator("[role=option]");
    await press(page, "Meta+f");
    const type = page.getByLabel("Any type");
    await expect(type).toBeFocused();
    await type.selectOption("link");
    await expect(options).toHaveCount(1);
    // The keys are back with the items.
    await expect(page.locator(".search")).toBeFocused();
    await press(page, "Enter");
    expect(await calls(page, "paste_items")).toEqual([{ ids: ["5"], plain: false }]);

    await type.selectOption("");
    await page.getByLabel("Any app").selectOption("Safari");
    await expect(options).toHaveCount(2);
    await page.getByLabel("Any date").selectOption("week");
    await expect(options).toHaveCount(2);
    await type.selectOption("file");
    await expect(page.getByText("Nothing fits these filters.")).toBeVisible();
    await page.getByRole("button", { name: "Clear" }).click();
    await expect(options).toHaveCount(7);
  });
}

test("dates are counted from midnight", async ({ page }) => {
  await open(page, "preview");
  await press(page, "Meta+f");
  await page.getByLabel("Any date").selectOption("week");
  const { filter } = (await calls(page, "search")).slice(-1)[0];
  const since = new Date(filter.since);
  expect([since.getHours(), since.getMinutes()]).toEqual([0, 0]);
  const days = (Date.now() - filter.since) / 86_400_000;
  expect(days).toBeGreaterThan(5.9);
  expect(days).toBeLessThan(7.1);
});

test("keys in a filter do not reach the items", async ({ page }) => {
  await open(page, "preview");
  await press(page, "Meta+f", "Backspace", "Delete");
  expect(await calls(page, "delete_items")).toEqual([]);
  await press(page, "Escape");
  await expect(page.locator(".search")).toBeFocused();
  expect(await calls(page, "hide_window")).toEqual([]);
});

test("closing the filters or the window removes them", async ({ page }) => {
  await open(page, "preview");
  const options = page.locator("[role=option]");
  for (const close of [() => press(page, "Meta+f"), () => fire(page, "window-shown", "history")]) {
    await press(page, "Meta+f");
    await page.getByLabel("Any type").selectOption("color");
    await expect(options).toHaveCount(1);
    expect(await selected(page)).toEqual(["6"]);
    await close();
    await expect(options).toHaveCount(7);
    await expect(page.locator(".filter-bar")).toHaveCount(0);
  }
});
