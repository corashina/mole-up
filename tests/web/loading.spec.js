import { budgets, expect, report, startHouse, state, test } from "./fixtures.js";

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

/** Waits for the house and returns how long it took since the click. */
async function loadTime(page) {
  const time = await page.waitForFunction(() => {
    const ready = performance.getEntriesByName("mole:house-ready")[0];
    return ready && ready.startTime - window.clicked;
  });
  return time.jsonValue();
}

test("the largest house loads quickly, and faster the second time", async ({ page }) => {
  await watchClicks(page);
  await startHouse(page, { house: "Grand mansion", won: BEFORE_THE_MANSION });
  const first = await loadTime(page);
  report("the mansion loads in", first, budgets.largestHouseMs, "ms");
  expect(first).toBeLessThan(budgets.largestHouseMs);
  const start = await state(page);
  expect(start.mole[0], "it is the mansion, where the mole starts far from the middle").toBeLessThan(-20);

  await page.keyboard.down("KeyW");
  await expect.poll(async () => (await state(page)).mole).not.toEqual(start.mole);
  await page.keyboard.up("KeyW");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Restart this house" }).click();
  await page.getByRole("button", { name: "Restart this house" }).last().click();
  const second = await loadTime(page);
  report("the mansion starts again in", second, budgets.largestHouseMs, "ms");
  expect(second).toBeLessThan(first);
  expect(await state(page)).toMatchObject({ house: true, drawn: true, collapsed: 0, mole: start.mole });
});

test("the player can leave a house while it loads", async ({ page }) => {
  await page.goto("./");
  await page.getByRole("button", { name: "Pick a house" }).click();
  // All in one go, because the shed loads in less time than a test needs for a click.
  await page.evaluate(() => {
    const click = (name) =>
      [...document.querySelectorAll("button")].findLast((button) => button.textContent.includes(name)).click();
    click("Garden shed");
    window.dispatchEvent(new KeyboardEvent("keydown", { code: "Escape" }));
    click("Leave this house");
    // The game asks whether the player is sure.
    click("Leave this house");
  });
  await expect(page.getByText("Digging to the")).toBeHidden();
  expect(await state(page)).toMatchObject({ house: false });

  await page.getByRole("button", { name: "Garden shed" }).click();
  await expect(page.getByText("Digging to the")).toBeVisible();
  await expect.poll(() => state(page)).toMatchObject({ house: true, drawn: true });
  await expect(page.getByText("Digging to the")).toBeHidden();
});
