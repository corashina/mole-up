import { FIRST, budgets, clickAll, drawNothing, expect, report, startFight, state, test } from "./fixtures.js";

/** All houses. The game gets the next one that stands ready in the menu, and here none is left. */
const EVERY_HOUSE = [
  "garden_shed",
  "holiday_cabin",
  "brick_cottage",
  "bungalow",
  "beach_house",
  "garden_villa",
  "town_house",
  "farmhouse",
  "glass_villa",
  "grand_mansion",
];

/** Notes when the player clicks, and forgets when the last house was ready. */
const watchClicks = (page) =>
  page.addInitScript(() => {
    window.addEventListener(
      "click",
      () => {
        performance.clearMarks("wars:house-ready");
        window.clicked = performance.now();
      },
      true,
    );
  });

/** Waits for the houses and returns how long it took since the click. */
async function loadTime(page) {
  const time = await page.waitForFunction(() => {
    const ready = performance.getEntriesByName("wars:house-ready")[0];
    return ready && ready.startTime - window.clicked;
  });
  return time.jsonValue();
}

test("the largest houses load quickly, and faster the second time", async ({ page }) => {
  await watchClicks(page);
  await startFight(page, { house: "Grand mansion", won: EVERY_HOUSE, atOnce: true });
  const first = await loadTime(page);
  report("the mansion loads in", first, budgets.largestHouseMs, "ms");
  expect(first).toBeLessThan(budgets.largestHouseMs);
  const start = await state(page);

  await page.keyboard.down("KeyW");
  await expect.poll(async () => (await state(page)).you).not.toEqual(start.you);
  await page.keyboard.up("KeyW");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Start again" }).click();
  await page.getByRole("button", { name: "Start again" }).last().click();
  const second = await loadTime(page);
  report("the mansion starts again in", second, budgets.largestHouseMs, "ms");
  expect(second).toBeLessThan(first);
  expect(await state(page)).toMatchObject({ house: true, drawn: true, yours: 0, theirs: 0, you: start.you });
});

test("the next house is ready before the player picks it", async ({ page }) => {
  await watchClicks(page);
  await drawNothing(page);
  await page.goto("./");
  await expect(page.getByRole("button", { name: "Pick a house" })).toBeVisible();
  await expect.poll(async () => (await state(page)).ahead, { timeout: 10_000 }).toBe(true);
  await page.getByRole("button", { name: "Pick a house" }).click();
  await clickAll(page, [FIRST, "Start the fight"]);
  const time = await loadTime(page);
  report("the next house starts in", time, budgets.nextHouseMs, "ms");
  expect(time).toBeLessThan(budgets.nextHouseMs);
  expect(await state(page)).toMatchObject({ house: true, drawn: true });
});
