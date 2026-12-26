import { FIRST, NO_FRAME_LIMIT, checkFrameWork, drawNothing, expect, look, startTiming, state, steadyFrames, test } from "./fixtures.js";

const button = (page, name) => page.locator(".layer:not(.behind)").getByRole("button", { name });

test.use(NO_FRAME_LIMIT);

test("an ordered tornado walks over the neighbour's house", async ({ page }) => {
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

  await page.mouse.click(400, 300, { button: "right" });
  await button(page, /^Tornado/).press("Enter");
  await expect.poll(() => state(page)).toMatchObject({ phone: true, paused: false });
  await look(page, 0, 0.1);
  await expect(page.locator(".advice")).toContainText("Let the tornado walk there");
  await startTiming(page);
  await page.mouse.down();
  await expect.poll(async () => (await state(page)).storms).toBe(1);
  await page.mouse.up();
  expect(await state(page)).toMatchObject({ theirs: 0 });

  await expect.poll(async () => (await state(page)).theirs, { timeout: 60_000 }).toBeGreaterThan(0.03);
  await expect.poll(async () => (await state(page)).storms, { timeout: 90_000 }).toBe(0);
  await checkFrameWork(page, "work in a storm");
});
