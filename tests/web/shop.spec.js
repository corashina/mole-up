import { FIRST, PROGRESS, drawNothing, expect, saveOf, state, test } from "./fixtures.js";

const button = (page, name) => page.locator(".layer:not(.behind)").getByRole("button", { name });
const saved = (page) => page.evaluate((key) => JSON.parse(localStorage.getItem(key).slice(9)).data, PROGRESS);

/** Opens the list of houses with this save, unless the game has saved something since. */
async function open(page, save) {
  await drawNothing(page);
  await page.addInitScript(
    ([key, save]) => {
      Element.prototype.requestPointerLock = () => {};
      localStorage.getItem(key) ?? localStorage.setItem(key, save);
    },
    [PROGRESS, save],
  );
  await page.goto("./");
  await button(page, "Pick a house").click();
}

test("a player buys the plane, keeps it after a reload and has it in the fight", async ({ page }) => {
  await open(page, saveOf([], { money: 200 }));
  await button(page, "Shop").click();
  await button(page, /^By phone/).click();
  await button(page, /^Piano by plane: Buy/).press("Enter");
  await expect(button(page, /^Piano by plane: Costs/)).toHaveAttribute("aria-disabled", "true");
  const { money, tools } = await saved(page);
  expect(tools).toEqual({ plane: 1 });
  expect(money).toBeLessThan(200);
  await expect(page.locator(".coins")).toContainText(String(money));

  await page.reload();
  await button(page, "Pick a house").click();
  await button(page, FIRST).click();
  await expect(button(page, /Piano by plane/)).toHaveAttribute("aria-pressed", "true");
  await button(page, "Start the fight").click();
  await expect.poll(() => state(page)).toMatchObject({ house: true });
  await page.keyboard.press("Digit2");
  await expect.poll(() => state(page)).toMatchObject({ phone: true });
});
