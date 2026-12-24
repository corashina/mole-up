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

test("a tool that stays at home is not in the fight", async ({ page }) => {
  await open(page, saveOf([], { money: 0, tools: { plane: 1 } }));
  await button(page, FIRST).click();
  await button(page, /Piano by plane/).click();
  await expect(button(page, /Piano by plane/)).toHaveAttribute("aria-pressed", "false");
  await button(page, "Start the fight").click();
  await expect.poll(() => state(page)).toMatchObject({ house: true });
  await page.keyboard.press("Digit2");
  const { steps } = await state(page);
  await expect.poll(async () => (await state(page)).steps).toBeGreaterThan(steps + 10);
  expect(await state(page)).toMatchObject({ phone: false });
});

test("the shop works with the keyboard alone and goes back to where the player was", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  await open(page, saveOf([], { money: 200 }));
  await button(page, FIRST).press("Enter");
  // The way into the fight has the focus. After it come the way back and the shop.
  await button(page, "Start the fight").waitFor();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await expect(button(page, "Shop")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.locator(".shop")).toBeVisible();
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await saved(page)).tools).toEqual({ plane: 1 });

  // The arrow keys open another shelf, and what they stop at is shown close up.
  await page.keyboard.press("ArrowLeft");
  await expect(page.locator(".tile[aria-current]")).toBeFocused();
  await button(page, /^Machines/).click();
  await expect(page.locator(".close-up")).toContainText("Catapult");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await expect(page.locator(".close-up")).not.toContainText("Catapult");

  await page.keyboard.press("Escape");
  await expect(button(page, "Start the fight")).toBeVisible();
  await expect(button(page, "Shop")).toBeFocused();
});
