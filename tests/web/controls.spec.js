import { expect, look, startFight, state, test } from "./fixtures.js";

test("the mouse looks around and throws, and the keys move", async ({ page }) => {
  await startFight(page);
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

test("the fence stops the player, and R leads back to the garden", async ({ page }) => {
  await startFight(page);
  const { you: start } = await state(page);
  await page.keyboard.down("KeyW");
  await expect.poll(async () => (await state(page)).you[2]).toBeLessThan(0.5);
  await page.waitForTimeout(300);
  await page.keyboard.up("KeyW");
  expect((await state(page)).you[2]).toBeGreaterThan(0);
  await page.keyboard.press("KeyR");
  await expect.poll(async () => (await state(page)).you).toEqual(start);
});

test("the number keys take a tool in the hand", async ({ page }) => {
  await startFight(page, { tools: { plane: 1 } });
  await page.keyboard.press("Digit2");
  await expect.poll(() => state(page)).toMatchObject({ phone: true });
  await expect(page.locator(".hud")).toContainText("Piano by plane");
  await page.keyboard.press("Digit1");
  await expect.poll(() => state(page)).toMatchObject({ phone: false });
});

test("losing the mouse pauses the game and lets go of every key", async ({ page }) => {
  await startFight(page, { holdMouse: true });
  await page.keyboard.down("KeyW");
  await expect.poll(() => state(page)).toMatchObject({ forward: 1 });
  await page.evaluate(() => document.exitPointerLock());
  await expect.poll(() => state(page)).toMatchObject({ forward: 0, paused: true });

  const { steps } = await state(page);
  await page.waitForTimeout(300);
  expect((await state(page)).steps, "the world stands still").toBe(steps);
});
