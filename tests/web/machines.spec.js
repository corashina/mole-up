import { expect, startFight, state, test, walkTo } from "./fixtures.js";

/** The stone that lies nearest to the player. Nothing once the player carries one. */
const nearest = (state) => {
  const far = ([x, , z]) => Math.hypot(x - state.you[0], z - state.you[2]);
  return state.carried > 0 ? null : state.lying.sort((a, b) => far(a) - far(b))[0];
};

/** Presses the key for as long as a finger does. */
async function pressUse(page) {
  await page.keyboard.down("KeyE");
  await expect.poll(() => state(page)).toMatchObject({ act: true });
  await page.waitForTimeout(100);
  await page.keyboard.up("KeyE");
}

test("a catapult takes stones from the garden and fires them by itself", async ({ page }) => {
  test.setTimeout(60_000);
  await startFight(page);
  const place = page.locator(".place", { hasText: /\d\/4/ });
  await expect(place).toHaveAttribute("data-state", "empty");
  await expect(place.locator(".ammo")).toHaveText("0/4");

  await walkTo(page, nearest, 0);
  await expect(page.locator(".supplies")).toContainText(/\u00d7[12]/);
  await walkTo(page, () => [-4, 0, 4.5], 1.6);
  await expect(page.locator(".prompt")).toContainText("Load the catapult");
  // Two can lie so close together that both come along.
  const { carried } = await state(page);
  await pressUse(page);
  await expect.poll(async () => (await state(page)).carried).toBe(0);
  // Nobody aims, and nobody presses anything.
  await expect.poll(async () => (await state(page)).theirs, { timeout: 20_000 }).toBeGreaterThan(0);
  await expect(place.locator(".ammo")).toHaveText(`${carried - 1}/4`);
});

test("a laser works by itself once it is switched on", async ({ page }) => {
  test.setTimeout(60_000);
  await startFight(page, { tools: { laser: 1 } });
  // The catapult stands in the straight way.
  await walkTo(page, () => [-5.5, 0, 7], 0.4);
  await walkTo(page, () => [-7.5, 0, 4.5], 1.6);
  await expect(page.locator(".prompt")).toContainText("Switch on the laser");
  await pressUse(page);
  await expect(page.locator(".prompt")).toBeHidden();
  await expect.poll(async () => (await state(page)).theirs, { timeout: 20_000 }).toBeGreaterThan(0);
});
