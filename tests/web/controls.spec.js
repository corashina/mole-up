import { expect, startHouse, state, test } from "./fixtures.js";

/**
 * Moves a captured mouse. Playwright's own mouse cannot do this: a headless browser jumps back
 * after every move, so all movement adds up to nothing.
 */
const look = (page, right, down) =>
  page.evaluate(
    ([movementX, movementY]) =>
      window.dispatchEvent(new MouseEvent("mousemove", { movementX, movementY })),
    [right, down],
  );

test("the mouse looks around and digs, and the keys move", async ({ page }) => {
  await startHouse(page);
  // Right after it captures the mouse, a browser may report a jump that the game ignores.
  await page.waitForTimeout(100);

  const before = await state(page);
  expect(before.dig, "starting a house does not dig").toBe(false);
  await look(page, 100, -50);
  await expect.poll(async () => (await state(page)).yaw - before.yaw, "right turns right").toBeCloseTo(0.23, 2);
  const after = await state(page);
  expect(after.pitch - before.pitch, "up looks up").toBeCloseTo(0.115, 2);

  await page.mouse.down();
  await page.keyboard.down("KeyW");
  await expect.poll(() => state(page)).toMatchObject({ dig: true, forward: 1 });
  await page.mouse.up();
  await page.keyboard.up("KeyW");
  await expect.poll(() => state(page)).toMatchObject({ dig: false, forward: 0 });
});

test("losing the mouse pauses the game and lets go of every key", async ({ page }) => {
  await startHouse(page);
  await page.keyboard.down("KeyW");
  await expect.poll(() => state(page)).toMatchObject({ forward: 1 });
  await page.evaluate(() => document.exitPointerLock());
  await expect.poll(() => state(page)).toMatchObject({ forward: 0, paused: true });

  const { steps } = await state(page);
  await page.waitForTimeout(300);
  expect((await state(page)).steps, "the world stands still").toBe(steps);
});
