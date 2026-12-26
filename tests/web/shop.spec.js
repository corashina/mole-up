import { FIRST, PROGRESS, drawNothing, expect, state, test } from "./fixtures.js";

const button = (page, name) => page.locator(".layer:not(.behind)").getByRole("button", { name });
const saved = (page) => page.evaluate((key) => JSON.parse(localStorage.getItem(key).slice(9)).data, PROGRESS);

test("a new player chooses the plane, keeps it after a reload and has it in the fight", async ({ page }) => {
  await drawNothing(page);
  await page.addInitScript(() => {
    Element.prototype.requestPointerLock = () => {};
  });
  await page.goto("./");
  await button(page, "Pick a house").click();
  await button(page, FIRST).click();
  await expect(button(page, "Choose your tools")).toBeFocused();
  await button(page, "Choose your tools").click();
  await page.locator(".tile[data-id=plane]").click();
  await button(page, /^Piano by plane: Buy/).press("Enter");
  await expect(button(page, /^Piano by plane: Costs/)).toHaveAttribute("aria-disabled", "true");
  const { money, tools } = await saved(page);
  expect(tools).toEqual({ plane: 1 });
  expect(money).toBeLessThan(300);
  await expect(page.locator(".coins")).toContainText(String(money));

  await page.reload();
  await button(page, "Pick a house").click();
  await button(page, FIRST).click();
  await expect(page.locator(".tile[data-id=plane]")).toHaveAttribute("aria-pressed", "true");
  await button(page, "Start the fight").click();
  await expect.poll(() => state(page)).toMatchObject({ house: true });
  await page.keyboard.press("Digit1");
  await expect.poll(() => state(page)).toMatchObject({ phone: true });
});
