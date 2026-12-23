import { budgets, drawNothing, expect, FIRST, report, startFight, state, test } from "./fixtures.js";

const BEFORE_THE_MANSION = [
  "garden_shed",
  "holiday_cabin",
  "brick_cottage",
  "bungalow",
  "beach_house",
  "garden_villa",
  "town_house",
  "farmhouse",
  "glass_villa",
];

/** Notes when the player clicks, and forgets when the last house was ready. */
const watchClicks = (page) =>
  page.addInitScript(() => {
    window.addEventListener(
      "click",
      () => {
        performance.clearMarks("mole:house-ready");
        window.clicked = performance.now();
      },
      true,
    );
  });

/** Waits for the houses and returns how long it took since the click. */
async function loadTime(page) {
  const time = await page.waitForFunction(() => {
    const ready = performance.getEntriesByName("mole:house-ready")[0];
    return ready && ready.startTime - window.clicked;
  });
  return time.jsonValue();
}

test("the largest houses load quickly, and faster the second time", async ({ page }) => {
  await watchClicks(page);
  await startFight(page, { house: "Grand mansion", won: BEFORE_THE_MANSION });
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

test("the player can leave a fight while it loads", async ({ page }) => {
  await drawNothing(page);
  await page.goto("./");
  await page.getByRole("button", { name: "Pick a house" }).click();
  // All in one go, because a house loads in less time than a test needs for a click.
  await page.evaluate((first) => {
    const click = (name) =>
      [...document.querySelectorAll("button")].findLast((button) => button.textContent.includes(name)).click();
    click(first);
    click("Start the fight");
    window.dispatchEvent(new KeyboardEvent("keydown", { code: "Escape" }));
    click("Leave this fight");
    // The game asks whether the player is sure.
    click("Leave this fight");
  }, FIRST);
  await expect(page.getByText("Building the")).toBeHidden();
  expect(await state(page)).toMatchObject({ house: false });

  await page.getByRole("button", { name: FIRST }).click();
  await page.getByRole("button", { name: "Start the fight" }).click();
  await expect(page.getByText("Building the")).toBeVisible();
  await expect.poll(() => state(page)).toMatchObject({ house: true, drawn: true });
  await expect(page.getByText("Building the")).toBeHidden();
});
