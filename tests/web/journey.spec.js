// What every player goes through, in every browser.
import { digUnderShed, expect, saveOf, startHouse, state, test } from "./fixtures.js";

const PROGRESS = "mole-up.progress";
const button = (page, name) => page.locator(".layer:not(.behind)").getByRole("button", { name });
const progress = (page) => page.evaluate((key) => JSON.parse(localStorage.getItem(key).slice(9)).data, PROGRESS);

test("a player wins the shed, buys claws and finds both again after a reload", async ({ page }) => {
  test.setTimeout(180_000);
  await startHouse(page);
  await page.waitForFunction(() => window.gameState().drawn);
  await digUnderShed(page);
  await expect.poll(async () => (await state(page)).won, { timeout: 90_000 }).toBe(true);

  await page.keyboard.press("Escape");
  await button(page, "Take the coins and go").click();
  await expect(page.getByText("House lies down")).toBeVisible();
  await button(page, "Spend coins").click();
  const { money } = await progress(page);
  expect(money).toBeGreaterThanOrEqual(120);
  await button(page, "Upgrade for 120").click();
  await expect.poll(() => progress(page)).toMatchObject({ money: money - 120, loadout: { claws: 2 } });

  await page.reload();
  await button(page, "Pick a house").click();
  await expect(page.locator(".coins")).toContainText(String(money - 120));
  await expect(page.locator(".lot:not([aria-disabled])")).toHaveText([/Garden shed/, /Holiday cabin/]);
});

test("a damaged save falls back to the one before it", async ({ page }) => {
  await page.addInitScript(
    ([key, older, damaged]) => {
      localStorage.setItem(`${key}.backup`, older);
      localStorage.setItem(key, damaged);
    },
    [PROGRESS, saveOf(["garden_shed"], { money: 333 }), saveOf(["garden_shed"], { money: 500 }).slice(0, -9)],
  );
  await page.goto("./");
  await expect(page.getByText("We dug up your older save")).toBeVisible();
  await button(page, "Got it").click();
  await button(page, "Pick a house").click();
  await expect(page.locator(".coins")).toContainText("333");
});

test("a save that is beyond repair starts a new game", async ({ page }) => {
  await page.addInitScript((key) => localStorage.setItem(key, "rubbish"), PROGRESS);
  await page.goto("./");
  await expect(page.getByText("Your save is beyond repair")).toBeVisible();
  await button(page, "Got it").click();
  await button(page, "Pick a house").click();
  await expect(page.locator(".lot:not([aria-disabled])")).toHaveText(/Garden shed/);
});

// The two tests below describe bugs. They must fail until the bug is fixed, and then `.fail` goes.

test.fail("bought claws dig through gravel", async ({ page }) => {
  test.setTimeout(60_000);
  const before = [
    "garden_shed", "holiday_cabin", "brick_cottage", "bungalow", "beach_house",
    "garden_villa", "town_house", "farmhouse", "glass_villa",
  ];
  await startHouse(page, { house: "Grand mansion", won: before, loadout: { claws: 4 } });
  await page.waitForFunction(() => window.gameState().drawn);
  await page.mouse.move(320, 180);
  await page.evaluate(() => window.dispatchEvent(new MouseEvent("mousemove", { movementY: 2000 })));
  await page.mouse.down();
  await page.keyboard.down("KeyW");
  const { steps } = await state(page);
  await expect.poll(async () => (await state(page)).steps, { timeout: 40_000 }).toBeGreaterThan(steps + 480);
  // Gravel starts 2.4 m down in this garden.
  expect((await state(page)).mole[1]).toBeLessThan(-3);
});

test.fail("Enter presses the button that has the focus", async ({ page }) => {
  await page.goto("./");
  // What a click does that ends beside the button, and what a screen reader does.
  await button(page, "Settings").focus();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Mouse and comfort")).toBeVisible({ timeout: 3000 });
});
