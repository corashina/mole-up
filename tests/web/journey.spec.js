// What every player goes through, in every browser.
import { FIRST, PROGRESS, attack, expect, saveOf, startFight, state, test } from "./fixtures.js";

const button = (page, name) => page.locator(".layer:not(.behind)").getByRole("button", { name });

test("a player walks, breaks the neighbour's house and leaves", async ({ page }) => {
  test.setTimeout(180_000);
  await startFight(page);
  await page.waitForFunction(() => window.gameState().drawn);
  const { you } = await state(page);
  await page.keyboard.down("KeyA");
  await expect.poll(async () => (await state(page)).you[0]).toBeLessThan(you[0] - 0.5);
  await page.keyboard.up("KeyA");
  await attack(page, 0.02, 120);
  const { theirs, coins } = await state(page);
  expect(theirs).toBeGreaterThan(0);
  expect(coins, "damage pays at once").toBeGreaterThan(0);
  await page.keyboard.press("Escape");
  await button(page, "Leave this fight").click();
  await button(page, "Leave this fight").click();
  await expect.poll(() => state(page)).toMatchObject({ house: false });
});

test("a damaged save falls back to the one before it", async ({ page }) => {
  await page.addInitScript(
    ([key, older, damaged]) => {
      localStorage.setItem(`${key}.backup`, older);
      localStorage.setItem(key, damaged);
    },
    [PROGRESS, saveOf(["brick_cottage"], { money: 333 }), saveOf(["brick_cottage"], { money: 500 }).slice(0, -9)],
  );
  await page.goto("./");
  await expect(page.getByText("older save")).toBeVisible();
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
  await expect(page.locator(".lot:not([aria-disabled])")).toContainText(FIRST);
});
