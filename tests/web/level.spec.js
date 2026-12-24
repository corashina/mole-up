import { FIRST, PROGRESS, attack, checkFrameWork, expect, hurry, startFight, startTiming, state, steadyFrames, test } from "./fixtures.js";

test("a player who throws rocks and calls planes wins, and the win is saved", async ({ page }) => {
  test.setTimeout(900_000);
  await steadyFrames(page);
  await startFight(page, { tools: { plane: 1 } });
  await page.waitForFunction(() => window.gameState().drawn);
  await startTiming(page);
  await attack(page);
  // The neighbour may win too. A real player would try again.
  for (let again = 0; again < 3 && (await state(page)).winner === "neighbour"; again += 1) {
    await checkFrameWork(page, "work in a lost fight");
    await page.getByRole("button", { name: "Try again" }).click();
    // Loading has a limit of its own.
    await page.waitForFunction(() => window.gameState().winner === null && window.gameState().drawn);
    await startTiming(page);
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

test("a player who pauses right after the end still gets the result", async ({ page }) => {
  test.setTimeout(300_000);
  await hurry(page);
  await startFight(page);
  await attack(page);
  const { winner } = await state(page);
  expect(winner).not.toBeNull();
  // The last pieces are still falling, and the result has not come up by itself.
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "Pick another house" })).toBeVisible({ timeout: 2_000 });
  await expect(page.getByRole("button", { name: "Leave this fight" })).toBeHidden();
  const [result, money] = await page.evaluate((key) => {
    const { houses, money } = JSON.parse(localStorage.getItem(key).slice(9)).data;
    return [houses.garden_shed, money];
  }, PROGRESS);
  expect(result.completed).toBe(winner === "you");
  // The house goes on falling behind the result, so only the result itself says what was saved.
  await expect(page.locator("body")).toContainText(`Their house${result.best_collapse_percent}% down`);
  if (winner === "you") {
    expect(result.best_collapse_percent).toBeGreaterThanOrEqual(70);
  }
  expect(money).toBeGreaterThan(0);

  // The shop lies over the result, and must not end the fight a second time.
  await page.getByRole("button", { name: "Shop" }).click();
  await expect(page.locator(".shop")).toBeVisible();
  await expect(page.locator(".coins")).toContainText(String(money));
});
