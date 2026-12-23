import { expect, startHouse, state, test } from "./fixtures.js";

test("one press of the surface key takes the mole out of its tunnel", async ({ page }) => {
  test.setTimeout(90_000);
  await startHouse(page);
  await page.evaluate(() => window.dispatchEvent(new MouseEvent("mousemove", { movementX: 0, movementY: 400 })));
  await page.mouse.move(320, 180);
  await page.mouse.down();
  await page.keyboard.down("KeyW");
  await expect.poll(async () => (await state(page)).mole[1], { timeout: 30_000 }).toBeLessThan(-2);
  await page.mouse.up();
  await page.keyboard.up("KeyW");

  await page.keyboard.press("KeyR", { delay: 200 });
  await expect.poll(async () => (await state(page)).mole[1], { timeout: 30_000 }).toBeGreaterThan(0.25);
  // It ends with a look at the house, which stands in the middle of the garden.
  await expect
    .poll(async () => {
      const { mole, yaw } = await state(page);
      return Math.abs(Math.atan2(-mole[0], mole[2]) - yaw);
    })
    .toBeLessThan(0.3);
});
