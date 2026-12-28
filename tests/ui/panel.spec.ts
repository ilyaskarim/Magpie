import { expect, test } from "@playwright/test";
import { calls, open, press } from "./backend";

test("cards are equally wide and the bar fits", async ({ page }) => {
  await open(page, "preview");
  await press(page, "ArrowRight", "Shift+ArrowRight");
  const widths = await page.locator(".card").evaluateAll((all) => all.map((c) => (c as HTMLElement).offsetWidth));
  expect(new Set(widths)).toEqual(new Set([232]));
  await press(page, "ArrowRight");
  expect(await page.locator(".keys").evaluate((k) => k.scrollWidth <= k.clientWidth)).toBe(true);
});

test("a copied video plays in the large preview, and other files stay pictures", async ({ page }) => {
  await open(page, "preview");
  // The second one is not really a video.
  await page.evaluate(() => ((window as any).videos = { "3/0": "/clip.mp4", "3/1": "/picture.png" }));
  await press(page, "ArrowRight", "ArrowRight", "Space");
  await page.setViewportSize({ width: 1240, height: 636 });
  const video = page.locator(".large-files video");
  await expect(video).toHaveCount(1);
  await expect(video).toHaveAttribute("controls", "");
  await expect(page.locator(".large-files figure")).toHaveCount(3);
  const state = () => video.evaluate((v: HTMLVideoElement) => ({ paused: v.paused, time: v.currentTime }));
  expect(await state()).toEqual({ paused: true, time: 0 });
  await video.evaluate((v: HTMLVideoElement) => v.play());
  await expect.poll(async () => (await state()).time).toBeGreaterThan(0);
  await press(page, "Space");
  await expect(video).toHaveCount(0);
});

test("space opens the large preview without moving the cards", async ({ page }) => {
  await open(page, "preview");
  await press(page, "Space");
  await page.setViewportSize({ width: 1240, height: 636 });
  await expect(page.getByText("The second paragraph.")).toBeVisible();
  await expect(page.locator(".search")).toHaveValue("");
  expect((await page.locator(".card").first().boundingBox())?.y).toBe(636 - 196 + 44);
  await press(page, "ArrowRight", "ArrowRight", "ArrowRight");
  await expect(page.locator(".large-content").getByText("Release notes")).toBeVisible();
  expect(await page.evaluate(() => (window as any).pwned)).toBeUndefined();
  await press(page, "Escape");
  await expect(page.locator(".large-preview")).toHaveCount(0);
  expect(await calls(page, "hide_window")).toHaveLength(0);
  expect(await calls(page, "set_preview_expanded")).toEqual([{ expanded: true }, { expanded: false }]);
  await press(page, "Escape");
  expect(await calls(page, "hide_window")).toHaveLength(1);
});

for (const label of ["preview", "main"] as const) {
  test(`a picture shows a loader in ${label} until it was read`, async ({ page }) => {
    await open(page, label);
    const loader = page.getByTitle("Processing…");
    await expect(loader).toHaveCount(0);
    await page.evaluate(() => (window as any).setProcessing("2", true));
    await expect(page.locator("#item-2").getByTitle("Processing…")).toBeVisible();
    await expect(loader).toHaveCount(1);
    await page.evaluate(() => (window as any).setProcessing("2", false));
    await expect(loader).toHaveCount(0);
  });
}

test("links show their site and colours their colour", async ({ page }) => {
  await open(page, "preview");
  await expect(page.locator("#item-5 b").first()).toHaveText("example.com");
  await expect(page.locator("#item-6 .swatch > span")).toHaveCSS("background-color", "rgb(245, 185, 66)");
});

for (const label of ["preview", "main"] as const) {
  test(`deleting moves things in ${label} only with animations on`, async ({ page }) => {
    await page.addInitScript(() => {
      const animate = Element.prototype.animate;
      (window as any).moved = 0;
      Element.prototype.animate = function (...args) {
        (window as any).moved++;
        return animate.apply(this, args);
      };
    });
    await open(page, label, { animations: true });
    const moved = () => page.evaluate(() => (window as any).moved as number);
    await expect(page.locator("html")).toHaveAttribute("data-animations", "");
    await press(page, "Backspace");
    await expect.poll(moved).toBeGreaterThan(1);
    await expect(page.locator(".leaving")).toHaveCount(0);

    await page.evaluate(() => (window as any).__TAURI_INTERNALS__.invoke("update_settings", { patch: { animations: false } }));
    await expect(page.locator("html")).not.toHaveAttribute("data-animations", "");
    const before = await moved();
    await press(page, "Backspace");
    await expect(page.locator("[role=option]")).toHaveCount(5);
    expect(await moved()).toBe(before);
  });
}
