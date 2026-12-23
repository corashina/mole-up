import { FIRST, PROGRESS, attack, checkFrameWork, expect, startFight, startTiming, state, steadyFrames, test } from "./fixtures.js";

test("a player who throws rocks and calls planes wins, and the win is saved", async ({ page }) => {
  test.setTimeout(900_000);
  await steadyFrames(page);
  await startFight(page, { tools: { plane: 1 } });
  await page.waitForFunction(() => window.gameState().drawn);
  await startTiming(page);
  await attack(page);
  // The neighbour may win too. A real player would try again.
  for (let again = 0; again < 3 && (await state(page)).winner === "neighbour"; again += 1) {
    await page.getByRole("button", { name: "Try again" }).click();
    await page.waitForFunction(() => window.gameState().winner === null && window.gameState().drawn);
    await attack(page);
  }
  expect(await state(page)).toMatchObject({ winner: "you" });
  expect((await state(page)).theirs).toBeGreaterThanOrEqual(0.7);
  // Let the last pieces land, because they cost time too.
  const { steps } = await state(page);
  await expect.poll(async () => (await state(page)).steps, { timeout: 60_000 }).toBeGreaterThan(steps + 180);
  await checkFrameWork(page, "work in a whole fight");

  await expect(page.getByRole("button", { name: "Pick another house" })).toBeVisible({ timeout: 20_000 });
  const saved = () => page.evaluate((key) => JSON.parse(localStorage.getItem(key).slice(9)).data, PROGRESS);
  expect((await saved()).money).toBeGreaterThan(0);
  await page.reload();
  await page.getByRole("button", { name: "Pick a house" }).click();
  const open = page.locator(".lot:not([aria-disabled])");
  await expect(open).toHaveCount(2);
  await expect(open.first()).toContainText(FIRST);
});

test("a player who does nothing loses parts of their house", async ({ page }) => {
  test.setTimeout(120_000);
  await startFight(page);
  // The neighbour waits for ten seconds.
  await expect.poll(async () => (await state(page)).steps, { timeout: 60_000 }).toBeGreaterThan(400);
  expect(await state(page)).toMatchObject({ yours: 0 });
  await expect.poll(async () => (await state(page)).yours, { timeout: 100_000 }).toBeGreaterThan(0);
  expect(await state(page)).toMatchObject({ theirs: 0, winner: null });
});
