import { expect, test } from "@playwright/test";
import { calls, open, press, selected } from "./backend";

const tab = (name: string) => `.view-button:text-is("${name}")`;

test("tab goes through the lists", async ({ page }) => {
  await open(page, "preview");
  for (const name of ["Pinned", "Replies", "Addresses", "All"]) {
    await press(page, "Tab");
    await expect(page.locator(tab(name))).toHaveAttribute("aria-pressed", "true");
  }
  await page.click(tab("Replies"));
  await expect(page.locator("[role=option]")).toHaveCount(2);
});

for (const label of ["preview", "main"] as const) {
  test(`command L puts an item in lists in ${label}`, async ({ page }) => {
    await open(page, label);
    await press(page, "Meta+l");
    const menu = page.getByRole("menu", { name: "Add to list" });
    await expect(menu.getByRole("menuitemcheckbox", { name: "Replies" })).toBeChecked();
    const box = (await menu.boundingBox())!;
    const size = page.viewportSize()!;
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(size.height);
    expect(box.x + box.width).toBeLessThanOrEqual(size.width);

    await press(page, "ArrowDown", "Enter");
    await expect(menu.getByRole("menuitemcheckbox", { name: "Addresses" })).toBeChecked();
    expect(await calls(page, "set_in_list")).toEqual([{ list: "a", ids: ["1"], included: true }]);
    expect(await calls(page, "paste_items")).toEqual([]);
    await press(page, "Escape");
    await expect(menu).toHaveCount(0);
    await expect(page.locator("input[type=text], input[type=search]").first()).toBeFocused();
  });
}

test("a new list takes the selected items", async ({ page }) => {
  await open(page, "preview");
  await press(page, "Shift+ArrowRight", "Meta+l");
  await page.getByRole("menuitem", { name: "New list…" }).click();
  await page.keyboard.type("Replies");
  await press(page, "Enter");
  await expect(page.getByRole("alert")).toHaveText("You already have a list with this name.");
  await page.keyboard.type(" 2");
  await press(page, "Enter");
  await expect(page.locator(tab("Replies 2"))).toBeVisible();
  expect((await calls(page, "create_list")).pop()).toEqual({ name: "Replies 2", ids: ["1", "2"] });
});

test("a list can be renamed and deleted", async ({ page }) => {
  await open(page, "main");
  await page.getByRole("navigation").getByRole("button", { name: "Lists" }).click();
  await page.click(tab("Replies"));
  await page.getByRole("button", { name: "Change Replies" }).click();
  await page.getByRole("menuitem", { name: "Rename…" }).click();
  await page.getByRole("textbox", { name: "List name" }).fill("Answers");
  await press(page, "Enter");
  await page.getByRole("button", { name: "Change Answers" }).click();
  await page.getByRole("menuitem", { name: "Delete list" }).click();
  expect(await calls(page, "delete_list")).toEqual([]);
  await page.getByRole("menuitem", { name: /^Delete\?/ }).click();
  expect(await calls(page, "delete_list")).toEqual([{ id: "r" }]);
  await expect(page.locator("[role=option]")).toHaveCount(7);
});

for (const label of ["preview", "main"] as const) {
  test(`command E edits in ${label}`, async ({ page }) => {
    await open(page, label);
    await press(page, "Meta+e");
    if (label === "preview") {
      await expect.poll(() => calls(page, "set_preview_expanded")).toEqual([{ expanded: true }]);
      await page.setViewportSize({ width: 1240, height: 636 });
    }
    const text = page.getByRole("textbox", { name: "Text", exact: true });
    await expect(text).toBeFocused();
    await expect(text).toHaveValue(/^The quarterly numbers/);
    await page.getByRole("textbox", { name: "Name, only in Magpie" }).fill("Reply");
    await text.fill("Shorter");
    await press(page, "Backspace", "ArrowLeft", "Space", "Meta+Enter");
    expect(await calls(page, "edit_item")).toEqual([{ id: "1", name: "Reply", text: "Short e", asNew: false }]);
    await expect(page.locator(".item-name")).toHaveText("Reply");
    expect(await selected(page)).toEqual(["1"]);
    expect(await calls(page, "delete_items")).toEqual([]);
    await press(page, "Enter");
    expect(await calls(page, "paste_items")).toHaveLength(1);
  });
}

test("a picture can only be named", async ({ page }) => {
  await open(page, "preview");
  await press(page, "ArrowRight", "Meta+e");
  await expect(page.locator(".editor textarea")).toHaveCount(0);
  await page.keyboard.type("Logo");
  await press(page, "Enter");
  expect(await calls(page, "edit_item")).toEqual([{ id: "2", name: "Logo", text: null, asNew: false }]);
});

test("an edit is kept when the window hides, and escape drops it", async ({ page }) => {
  await open(page, "preview");
  await press(page, "Meta+e");
  await page.locator(".editor textarea").fill("Draft");
  await page.evaluate(() => {
    window.dispatchEvent(new Event("blur"));
    (window as any).fire("window-shown");
  });
  await expect(page.locator(".editor textarea")).toHaveValue("Draft");
  await page.locator(".editor textarea").press("Escape");
  await expect(page.locator(".editor")).toHaveCount(0);
  expect(await calls(page, "edit_item")).toEqual([]);
});

test("a deleted original is marked", async ({ page }) => {
  await page.addInitScript(() => setTimeout(() => ((window as any).missing = { "3": "deleted" })));
  await open(page, "preview");
  await page.evaluate(() => {
    (window as any).missing = { "3": "deleted" };
    (window as any).fire("window-shown");
  });
  await expect(page.locator("#item-3 .missing").first()).toContainText("eleted");
});
