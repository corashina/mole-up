import { FIRST, PROGRESS, drawNothing, expect, saveOf, setUp, startFight, state, test } from "./fixtures.js";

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
  await startFight(page, { tools: { plane: 1 } });
  await open(page);
  await expect(button(page, /^Rocks/)).toBeFocused();
  await page.keyboard.press("KeyD");
  await expect(button(page, /^Catapult/)).toBeFocused();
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
  await startFight(page, { from: "back" });
  await open(page);
  await button(page, /^Catapult/).click();
  const tip = page.locator(".tip");
  await expect(tip).toContainText("It works in the front garden only");
  await setUp(page, 0, -4);
  await open(page);
  await button(page, /^Catapult/).click();
  // First to the stones, unless one lay right at the start and came along already.
  await expect(async () => {
    const { carried } = await state(page);
    const words = carried > 0 ? "Walk up to it" : "Walk over the stones";
    expect(await tip.textContent()).toContain(words);
  }).toPass({ timeout: 5000 });
  await expect(tip).toContainText(/\d+ m/);
});

test("a tool that is for sale leads to its place in the shop", async ({ page }) => {
  await drawNothing(page);
  await page.addInitScript(([key, save]) => localStorage.setItem(key, save), [PROGRESS, saveOf([], { money: 200 })]);
  await page.goto("./");
  await button(page, "Pick a house").click();
  await button(page, FIRST).click();
  await button(page, /^Piano by plane/).click();
  await expect(page.locator(".shop")).toBeVisible();
  await expect(button(page, /^Piano by plane: Buy/)).toBeFocused();
});
