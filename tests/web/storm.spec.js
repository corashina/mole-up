import {
  FIRST,
  checkFrameWork,
  drawNothing,
  expect,
  look,
  skipScene,
  startTiming,
  state,
  steadyFrames,
  test,
  toFrontGarden,
} from "./fixtures.js";

const button = (page, name) => page.locator(".layer:not(.behind)").getByRole("button", { name });

test("a storm by phone brings a tornado over the neighbour's house, in the rain", async ({ page }) => {
  test.setTimeout(150_000);
  await drawNothing(page);
  await steadyFrames(page);
  await page.addInitScript(() => {
    Element.prototype.requestPointerLock = () => {};
  });
  // Calls are free there.
  await page.goto("./");
  await button(page, "Free play").click();
  await button(page, FIRST).click();
  await button(page, "Start the fight").click();
  await expect.poll(() => state(page)).toMatchObject({ house: true, paused: false, drawn: true });
  await skipScene(page);
  await toFrontGarden(page);
  await page.evaluate(() => window.chooseWeather("rain"));

  await page.mouse.click(400, 300, { button: "right" });
  await button(page, /^Storm by phone/).press("Enter");
  await expect.poll(() => state(page)).toMatchObject({ phone: true, paused: false });
  await look(page, 0, 0.1);
  await expect(page.locator(".phone")).toContainText("Let the storm walk there");
  await startTiming(page);
  await page.mouse.down();
  await expect.poll(async () => (await state(page)).storms).toBe(1);
  await page.mouse.up();
  expect(await state(page)).toMatchObject({ weather: "rain", theirs: 0 });

  await expect.poll(async () => (await state(page)).theirs, { timeout: 60_000 }).toBeGreaterThan(0.03);
  await expect.poll(async () => (await state(page)).storms, { timeout: 90_000 }).toBe(0);
  await checkFrameWork(page, "work in a storm");
});
