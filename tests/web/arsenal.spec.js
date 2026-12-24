import { FIRST, PROGRESS, drawNothing, expect, saveOf, startFight, state, test } from "./fixtures.js";

const button = (page, name) => page.locator(".layer:not(.behind)").getByRole("button", { name });
const open = (page) => page.mouse.click(400, 300, { button: "right" });

test("the right mouse button opens the arsenal, and the fight waits", async ({ page }) => {
  await startFight(page, { tools: { plane: 1 } });
  await open(page);
  const arsenal = page.locator(".over-fight");
  await expect(arsenal).toContainText("Your arsenal");
  await expect(page.locator(".cell")).toHaveCount(4);
  await expect.poll(() => state(page)).toMatchObject({ paused: true });
  const { steps } = await state(page);
  await page.waitForTimeout(300);
  expect((await state(page)).steps, "the world stands still").toBe(steps);

  // The strip tells what the tool under the mouse does.
  await button(page, /^Piano by plane/).hover();
  await expect(page.locator(".strip")).toContainText("from the sky");
  await button(page, /^Piano by plane/).click();
  await expect(arsenal).toHaveCount(0);
  await expect.poll(() => state(page)).toMatchObject({ phone: true, paused: false });

  // The same button closes it, and nothing has changed.
  await open(page);
  await expect(arsenal).toBeVisible();
  await open(page);
  await expect(arsenal).toHaveCount(0);
  await expect.poll(() => state(page)).toMatchObject({ phone: true, paused: false, fire: false });
});

test("the arsenal works with the keyboard alone", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  await startFight(page, { tools: { plane: 1 } });
  await open(page);
  // The garden is at the left of the hand, and the calls are at the right, as on the display.
  await expect(button(page, /^Rocks/)).toBeFocused();
  await page.keyboard.press("KeyA");
  await expect(button(page, /^Catapult/)).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await expect(button(page, /^Rocks/)).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await expect(button(page, /^Piano by plane/)).toBeFocused();
  await page.keyboard.press("Digit2");
  await expect.poll(() => state(page)).toMatchObject({ phone: true, paused: false });
  await open(page);
  await expect(page.locator(".over-fight")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator(".over-fight")).toHaveCount(0);
  await expect.poll(() => state(page)).toMatchObject({ paused: false });
});

test("a machine that the player chooses gets an arrow that leads to it", async ({ page }) => {
  await startFight(page);
  await open(page);
  await button(page, /^Catapult/).click();
  const tip = page.locator(".tip");
  // First to the stones, unless one lay right at the start and came along already.
  await expect(async () => {
    const { carried } = await state(page);
    const words = carried > 0 ? "Walk up to it" : "Walk over the stones";
    expect(await tip.textContent()).toContain(words);
  }).toPass({ timeout: 5000 });
  await expect(tip).toContainText(/\d+ m/);
});

test("the arsenal shows only what the player has, and the shop the rest", async ({ page }) => {
  await drawNothing(page);
  await page.addInitScript(([key, save]) => localStorage.setItem(key, save), [PROGRESS, saveOf([], { money: 200 })]);
  await page.goto("./");
  await button(page, "Pick a house").click();
  await button(page, FIRST).click();
  // Rocks, the catapult and planks.
  await expect(page.locator(".cell")).toHaveCount(3);
  await button(page, "Shop").click();
  await expect(button(page, /^Piano by plane: Buy/)).toBeFocused();
});
