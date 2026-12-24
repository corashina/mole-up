import { FIRST, PROGRESS, attack, drawNothing, expect, hurry, look, saveOf, state, test } from "./fixtures.js";

const button = (page, name) => page.locator(".layer:not(.behind)").getByRole("button", { name });

async function openFreePlay(page, save) {
  await drawNothing(page);
  await page.addInitScript(
    ([key, save]) => {
      Element.prototype.requestPointerLock = () => {};
      localStorage.getItem(key) ?? localStorage.setItem(key, save);
    },
    [PROGRESS, save],
  );
  await page.goto("./");
  await button(page, "Free play").click();
}

test("free play opens the last house, with any tool and free calls", async ({ page }) => {
  const save = saveOf([], { money: 7 });
  await openFreePlay(page, save);
  await expect(page.locator(".lot")).toHaveCount(10);
  await expect(page.locator(".lot[aria-disabled]")).toHaveCount(0);
  await button(page, "Grand mansion").click();
  // Everything comes along, but the garden has room for five machines.
  const machines = page.locator(".cell[aria-pressed]");
  await expect(page.locator(".cell")).toHaveCount(27);
  await expect(machines).toHaveCount(9);
  await expect(page.locator(".cell[aria-pressed=true]")).toHaveCount(5);
  await expect(button(page, "Shop")).toHaveCount(0);
  await button(page, /^Catapult/).click();
  await button(page, /^Laser/).click();
  // The game acts on a click in its next frame, so a reload must not come before that.
  await expect(button(page, /^Laser/)).toHaveAttribute("aria-pressed", "true");

  // The choice is still there after a reload.
  await page.reload();
  await button(page, "Free play").click();
  await button(page, "Grand mansion").click();
  await expect(button(page, /^Laser/)).toHaveAttribute("aria-pressed", "true");
  await expect(button(page, /^Catapult/)).toHaveAttribute("aria-pressed", "false");

  await button(page, "Start the fight").click();
  await expect.poll(() => state(page)).toMatchObject({ house: true, coins: 0 });
  await page.mouse.click(400, 300, { button: "right" });
  await expect(page.locator(".cell")).toHaveCount(23);
  // A click there would move the mouse, and so turn the player.
  await button(page, /^Wrecking ball/).press("Enter");
  await expect.poll(() => state(page)).toMatchObject({ phone: true, paused: false });
  await look(page, 0, 0.1);
  const phone = page.locator(".phone");
  await expect(phone).toContainText("Free");
  await expect(phone).toContainText("Hit it there");
  await page.mouse.down();
  await expect(phone).toContainText(/Lands in|Hard at work/);
  await page.mouse.up();

  const saved = await page.evaluate((key) => localStorage.getItem(key), PROGRESS);
  expect(saved, "the real progress stays as it was").toBe(save);
  await page.keyboard.press("Escape");
  await button(page, "Leave this fight").click();
  await button(page, "Leave this fight").click();
  await button(page, "Back").click();
  await button(page, "Pick a house").click();
  await expect(page.locator(".lot:not([aria-disabled])")).toHaveCount(1);
  await expect(page.locator(".coins")).toContainText("7");
});

test("the end of a fight in free play earns and unlocks nothing", async ({ page }) => {
  test.setTimeout(300_000);
  const save = saveOf([], { money: 7 });
  await hurry(page);
  await openFreePlay(page, save);
  await button(page, FIRST).click();
  await button(page, "Start the fight").click();
  await expect.poll(() => state(page)).toMatchObject({ house: true });
  await attack(page);
  await page.keyboard.press("Escape");
  await expect(button(page, "Pick another house")).toBeVisible();
  await expect(page.locator(".result")).toContainText("Their house");
  await expect(page.locator(".result")).not.toContainText(/coins/i);
  await expect(button(page, "Shop")).toHaveCount(0);
  expect(await page.evaluate((key) => localStorage.getItem(key), PROGRESS)).toBe(save);
  await button(page, "Pick another house").click();
  await expect(page.locator(".lot")).toHaveCount(10);
  await expect(page.locator(".lot[aria-disabled]")).toHaveCount(0);
});
