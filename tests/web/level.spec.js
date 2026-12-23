import { checkFrameWork, digUnderShed, expect, startHouse, startTiming, state, steadyFrames, test } from "./fixtures.js";

test("a mole that digs under the garden shed wins the level", async ({ page }) => {
  test.setTimeout(240_000);
  await steadyFrames(page);
  await startHouse(page);
  await page.waitForFunction(() => window.gameState().drawn);
  await startTiming(page);
  await digUnderShed(page);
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
