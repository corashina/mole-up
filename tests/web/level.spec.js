import { readFileSync } from "node:fs";
import { expect, test } from "./fixtures.js";

const budgets = JSON.parse(readFileSync(new URL("budgets.json", import.meta.url), "utf8"));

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
  test.setTimeout(90_000);
  // Times the game's own work in every frame, like the speed test, but while the shed falls.
  await page.addInitScript(() => {
    window.frameWork = [];
    const original = window.requestAnimationFrame.bind(window);
    window.requestAnimationFrame = (callback) =>
      original((time) => {
        const start = performance.now();
        callback(time);
        window.frameWork.push(performance.now() - start);
      });
  });
  await page.goto("./");
  await page.waitForFunction(() => performance.getEntriesByName("mole:first-frame").length > 0);
  await page.locator("#game").click();
  await page.waitForFunction(() => document.pointerLockElement !== null);
  await page.mouse.down();
  await page.keyboard.down("KeyW");

  // Steers with mouse movement, as a player does.
  const reached = await page.evaluate(async (route) => {
    const pixelsPerRadian = 1 / 0.0023;
    let reached = 0;
    for (const target of route) {
      const giveUp = performance.now() + 8000;
      while (performance.now() < giveUp) {
        const { mole, yaw, pitch } = window.gameState();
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
        await new Promise((resolve) => setTimeout(resolve, 30));
      }
    }
    return reached;
  }, ROUTE);
  expect(reached, "the mole reaches every point").toBe(ROUTE.length);
  await page.mouse.up();
  await page.keyboard.up("KeyW");

  const state = () => page.evaluate(() => window.gameState());
  await expect.poll(async () => (await state()).won, { timeout: 20_000 }).toBe(true);
  // Let the last pieces land, because they cost time too.
  await page.waitForTimeout(3000);
  expect((await state()).damage).toBeGreaterThanOrEqual(0.7);

  const frames = await page.evaluate(() => window.frameWork.slice(20));
  frames.sort((a, b) => a - b);
  const p95 = frames[Math.floor(frames.length * 0.95)];
  const slowest = frames[frames.length - 1];
  console.log(`level: 95% of frames under ${p95.toFixed(1)} ms, slowest ${slowest.toFixed(1)} ms`);
  expect(p95).toBeLessThan(budgets.frameWorkP95Ms);
  expect(slowest).toBeLessThan(budgets.frameWorkMaxMs);
});
