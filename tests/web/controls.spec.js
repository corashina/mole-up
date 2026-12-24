import { expect, look, startFight, state, test } from "./fixtures.js";

test("the mouse looks around and throws, and the keys move", async ({ page }) => {
  await startFight(page);
  // The rock from the scene is still on its way.
  await expect.poll(async () => (await state(page)).flying).toBe(0);
  const before = await state(page);
  expect(before.fire, "starting a fight does not throw").toBe(false);
  await look(page, 0.23, 0.115);
  await expect.poll(async () => (await state(page)).yaw - before.yaw, "right turns right").toBeCloseTo(0.23, 2);
  const after = await state(page);
  expect(after.pitch - before.pitch, "up looks up").toBeCloseTo(0.115, 2);

  await page.mouse.down();
  await page.keyboard.down("KeyD");
  await expect.poll(() => state(page)).toMatchObject({ fire: true, right: 1 });
  await page.waitForTimeout(500);
  await page.mouse.up();
  await page.keyboard.up("KeyD");
  await expect.poll(() => state(page)).toMatchObject({ fire: false, right: 0, flying: 1 });
  expect((await state(page)).you[0], "the player walked to the right").toBeGreaterThan(before.you[0] + 0.5);
});
