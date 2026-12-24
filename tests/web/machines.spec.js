import { expect, pressUse, setUp, startFight, state, test, walkTo } from "./fixtures.js";

/** The stone that lies nearest to the player. Nothing once the player carries one. */
const nearest = (state) => {
  const far = ([x, , z]) => Math.hypot(x - state.you[0], z - state.you[2]);
  return state.carried > 0 ? null : state.lying.sort((a, b) => far(a) - far(b))[0];
};

test("a catapult takes stones from the garden and fires them by itself", async ({ page }) => {
  test.setTimeout(90_000);
  await startFight(page, { from: "back" });
  const place = page.locator(".place", { hasText: /\d\/4/ });
  await expect(place).toHaveAttribute("data-state", "off");
  await setUp(page, 0, -4);
  await expect(place).toHaveAttribute("data-state", "empty");
  await expect(place.locator(".ammo")).toHaveText("0/4");

  await walkTo(page, nearest, 0);
  await expect(page.locator(".purse")).toContainText(/\u00d7[12]/);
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
  test.setTimeout(90_000);
  await startFight(page, { tools: { laser: 1 }, from: "back" });
  // The catapult can wait in the shed.
  await setUp(page, 1, -5);
  await expect(page.locator(".prompt")).toContainText("Switch on the laser");
  await pressUse(page);
  await expect(page.locator(".prompt")).toBeHidden();
  await expect.poll(async () => (await state(page)).theirs, { timeout: 20_000 }).toBeGreaterThan(0);
});
