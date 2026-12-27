import { expect, test, type Page } from "@playwright/test";
import { calls, fire, open } from "./backend";

async function show(page: Page, states: string[], more = {}) {
  await page.evaluate(
    ([all, rest]) => {
      const entries = all.map((state, i) => ({ label: `Item ${i + 1}`, state }));
      Object.assign((window as any).stack, { entries }, rest);
    },
    [states, more] as const,
  );
  await fire(page, "stack-changed");
}

test("the stack says what is next", async ({ page }) => {
  await open(page, "stack");
  await expect(page.getByRole("status")).toHaveText("Everything you copy is added here.");

  await show(page, [], { paused: true });
  await expect(page.getByRole("status")).toContainText("Capture is paused.");

  await show(page, ["next", "waiting", "waiting"], { paused: false });
  await page.getByLabel("Order").selectOption("last");
  expect(await calls(page, "set_stack_order")).toEqual([{ lastFirst: true }]);

  await show(page, ["pasted", "next", "waiting"]);
  await expect(page.getByRole("status")).toContainText("1 of 3 pasted.");
  await expect(page.locator("[aria-current=true]")).toContainText("Item 2");
  await page.getByRole("button", { name: "Paste rest" }).click();
  expect(await calls(page, "paste_rest_of_stack")).toHaveLength(1);
  await page.getByRole("button", { name: "Start again" }).click();
  expect(await calls(page, "restart_stack")).toHaveLength(1);

  await show(page, ["pasted", "pasted"]);
  await expect(page.getByRole("status")).toContainText("All pasted.");
  await expect(page.getByRole("button", { name: "Paste rest" })).toHaveCount(0);
});

test("without the permission the stack asks for it", async ({ page }) => {
  await open(page, "stack");
  await show(page, ["next"], { trusted: false });
  await expect(page.getByRole("status")).toContainText("Allow Accessibility");
  await expect(page.getByRole("button", { name: "Open settings" })).toBeVisible();
});

test("the bird's menu opens the stack", async ({ page }) => {
  await open(page, "main");
  await page.locator("[aria-haspopup=menu]").first().click();
  await page.getByRole("menuitem", { name: /Paste Stack/ }).click();
  expect(await calls(page, "toggle_stack")).toHaveLength(1);
});
