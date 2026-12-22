import { expect, test } from "./fixtures.js";

const state = (page) => page.evaluate(() => window.gameState());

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
  await page.goto("./");
  await page.waitForFunction(() => window.gameState?.().steps > 0);

  await look(page, 100, 0);
  expect((await state(page)).yaw, "the mouse is free before the first click").toBe(0);

  await page.mouse.click(600, 300);
  await page.waitForFunction(() => document.pointerLockElement !== null);
  expect((await state(page)).dig, "the first click does not dig").toBe(false);

  const before = await state(page);
  await look(page, 100, -50);
  const after = await state(page);
  expect(after.yaw - before.yaw, "right turns right").toBeCloseTo(0.23, 2);
  expect(after.pitch - before.pitch, "up looks up").toBeCloseTo(0.115, 2);

  await page.mouse.down();
  await page.keyboard.down("KeyW");
  await expect.poll(() => state(page)).toMatchObject({ dig: true, forward: 1 });
  await page.mouse.up();
  await page.keyboard.up("KeyW");
  await expect.poll(() => state(page)).toMatchObject({ dig: false, forward: 0 });
});

test("leaving the game lets go of every key", async ({ page }) => {
  await page.goto("./");
  await page.waitForFunction(() => window.gameState?.().steps > 0);
  await page.mouse.click(600, 300);
  await page.waitForFunction(() => document.pointerLockElement !== null);
  await page.keyboard.down("KeyW");
  await expect.poll(() => state(page)).toMatchObject({ forward: 1 });
  await page.evaluate(() => document.exitPointerLock());
  await expect.poll(() => state(page)).toMatchObject({ forward: 0 });
});
