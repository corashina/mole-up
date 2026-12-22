import { checkFrameWork, expect, startHouse, state, test, timeFrames } from "./fixtures.js";

/** Points that the mole digs to, one after the other: down beside the shed, then under its pads. */
const ROUTE = [
  [-3.5, -1.2, 5.0],
  [-2.4, -1.0, 1.9],
  [0.0, -1.0, 1.9],
  [2.4, -1.0, 1.9],
  [2.4, -1.0, -1.9],
  [0.0, -1.0, -1.9],
  [-2.4, -1.0, -1.9],
];

test("a mole that digs under the garden shed wins the level", async ({ page }) => {
  test.setTimeout(240_000);
  await timeFrames(page);
  await startHouse(page);
  await page.waitForFunction(() => window.gameState().drawn);
  await page.evaluate(() => (window.frameWork.length = 0));
  await page.mouse.move(320, 180);
  await page.mouse.down();
  await page.keyboard.down("KeyW");

  // Steers with mouse movement, as a player does.
  const reached = await page.evaluate(async (route) => {
    const pixelsPerRadian = 1 / 0.0023;
    let reached = 0;
    for (const target of route) {
      const giveUp = window.gameState().steps + 8 * 60;
      while (window.gameState().steps < giveUp) {
        const { mole, yaw, pitch, steps } = window.gameState();
        const [x, y, z] = target.map((value, axis) => value - mole[axis]);
        if (Math.hypot(x, y, z) < 0.6) {
          reached += 1;
          break;
        }
        const turn = Math.atan2(x, -z) - yaw;
        const shortest = Math.atan2(Math.sin(turn), Math.cos(turn));
        const tilt = Math.atan2(y, Math.hypot(x, z)) - pitch;
        window.dispatchEvent(
          new MouseEvent("mousemove", {
            movementX: Math.round(shortest * pixelsPerRadian),
            movementY: Math.round(-tilt * pixelsPerRadian),
          }),
        );
        // The game follows the mouse once in each frame.
        while (window.gameState().steps === steps) {
          await new Promise((resolve) => setTimeout(resolve, 5));
        }
      }
    }
    return reached;
  }, ROUTE);
  expect(reached, "the mole reaches every point").toBe(ROUTE.length);
  await page.mouse.up();
  await page.keyboard.up("KeyW");

  await expect.poll(async () => (await state(page)).won, { timeout: 90_000 }).toBe(true);
  // Let the last pieces land, because they cost time too.
  const { steps } = await state(page);
  await expect.poll(async () => (await state(page)).steps, { timeout: 60_000 }).toBeGreaterThan(steps + 180);
  const { collapsed, residents } = await state(page);
  expect(collapsed).toBeGreaterThanOrEqual(0.7);
  // The shed is 5.4 m wide and 4.4 m long.
  expect(residents).toHaveLength(1);
  const [x, z] = residents[0];
  expect(Math.abs(x) > 2.7 || Math.abs(z) > 2.2, "the resident got out").toBe(true);

  await checkFrameWork(page, "work while the shed falls");
});
