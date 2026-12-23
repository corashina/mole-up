import { checkFrameWork, expect, startHouse, startTiming, state, steadyFrames, test } from "./fixtures.js";

const EVERYTHING = { claws: 4, sonar: 3, map: 2, vibration_sensor: 2, quiet_paws: 3 };
const BEFORE_THE_COTTAGE = ["garden_shed", "holiday_cabin"];

/** Looks down and digs until the test ends. */
async function digDown(page) {
  await page.evaluate(() => {
    // The game leaves out jumps of the mouse of more than 500 pixels.
    for (let i = 0; i < 2; i++) {
      window.dispatchEvent(new MouseEvent("mousemove", { movementY: 300 }));
    }
  });
  await page.mouse.move(320, 180);
  await page.mouse.down();
  await page.keyboard.down("KeyW");
}

test("the sonar finds the house, and says when it is not ready", async ({ page }) => {
  await startHouse(page, { house: "Brick cottage", won: BEFORE_THE_COTTAGE, loadout: { sonar: 3 } });
  expect((await state(page)).echoes).toBe(0);
  await page.keyboard.press("KeyQ");
  await expect.poll(async () => (await state(page)).echoes).toBeGreaterThan(5);
  await expect(page.locator(".sonar")).toBeVisible();
  await page.keyboard.press("KeyQ");
  await expect(page.locator(".hint")).toContainText("catching its breath");
});

test("without a sonar its key says what is missing", async ({ page }) => {
  await startHouse(page);
  await page.keyboard.press("KeyQ");
  await expect(page.locator(".hint")).toContainText("Sonar: not yours yet");
  await expect(page.locator(".sonar")).toBeHidden();
});

test("starting claws slip on gravel and the player reads why", async ({ page }) => {
  test.setTimeout(60_000);
  await startHouse(page, {
    house: "Town house",
    won: [...BEFORE_THE_COTTAGE, "brick_cottage", "bungalow", "beach_house", "garden_villa"],
  });
  await digDown(page);
  await expect(page.locator(".hint")).toContainText("Too hard for these claws. Level 3", { timeout: 20_000 });
});

test("all equipment at once stays within the time for a frame", async ({ page }) => {
  test.setTimeout(60_000);
  await steadyFrames(page);
  await startHouse(page, { house: "Brick cottage", won: BEFORE_THE_COTTAGE, loadout: EVERYTHING });
  await page.waitForFunction(() => window.gameState().drawn && window.gameState().sounds === 1, null, { timeout: 60_000 });
  await digDown(page);
  const { steps } = await state(page);
  await startTiming(page);
  await page.keyboard.press("KeyQ");
  await expect.poll(async () => (await state(page)).steps, { timeout: 40_000 }).toBeGreaterThan(steps + 240);
  await checkFrameWork(page, "All equipment");
  expect((await state(page)).weak_points).toBeGreaterThan(0);
});

test("a charge goes off after its fuse and costs one charge", async ({ page }) => {
  test.setTimeout(60_000);
  await startHouse(page, { loadout: { explosives: 1 } });
  await page.keyboard.press("KeyE");
  await expect(page.locator(".hint")).toContainText("Bang in");
  await expect(page.locator(".hint")).toBeHidden({ timeout: 40_000 });
  await page.keyboard.press("KeyE");
  await expect(page.locator(".hint")).toContainText("Out of charges");
});

test("a house that starts again gives back the charge and forgets the one in the soil", async ({ page }) => {
  test.setTimeout(60_000);
  await startHouse(page, { loadout: { explosives: 1 } });
  const start = await state(page);
  await page.keyboard.press("KeyE");
  await expect(page.locator(".hint")).toContainText("Bang in");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Restart this house" }).click();
  await page.getByRole("button", { name: "Restart this house" }).last().click();
  await expect.poll(() => state(page)).toMatchObject({ house: true, paused: false, mole: start.mole });
  await expect(page.locator(".hint")).toBeHidden();

  // Much longer than a fuse burns. The mole would fall into the hole.
  const { steps } = await state(page);
  await expect.poll(async () => (await state(page)).steps, { timeout: 40_000 }).toBeGreaterThan(steps + 360);
  expect((await state(page)).mole).toEqual(start.mole);
  await page.keyboard.press("KeyE");
  await expect(page.locator(".hint")).toContainText("Bang in");
});
