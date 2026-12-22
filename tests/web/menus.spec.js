import { expect, startHouse, state, test } from "./fixtures.js";

test("the title leads to ten houses, and only the shed is open", async ({ page }) => {
  await page.goto("./");
  await page.getByRole("button", { name: "Pick a house" }).click();
  await expect(page.locator(".lot")).toHaveCount(10);
  await expect(page.locator(".lot:not([aria-disabled])")).toHaveText(/Garden shed/);
});

test("the pause menu goes on, starts again and leaves", async ({ page }) => {
  await startHouse(page);
  await expect(page.locator(".hud")).toContainText("0% of 70% down");

  await page.keyboard.press("Escape");
  await expect.poll(() => state(page)).toMatchObject({ house: true, paused: true });
  await page.getByRole("button", { name: "Keep digging" }).click();
  await expect.poll(() => state(page)).toMatchObject({ house: true, paused: false });

  await page.evaluate(() => document.exitPointerLock());
  await page.getByRole("button", { name: "Restart this house" }).click();
  await expect.poll(() => state(page)).toMatchObject({ house: true, paused: false, yaw: 0 });

  await page.evaluate(() => document.exitPointerLock());
  await page.getByRole("button", { name: /Leave/ }).click();
  await expect.poll(() => state(page)).toMatchObject({ house: false, paused: false });
});

test("the displays leave the page alone while nothing changes", async ({ page }) => {
  await startHouse(page);
  await page.waitForTimeout(500);
  const changes = await page.evaluate(async () => {
    let seen = 0;
    const observer = new MutationObserver((records) => (seen += records.length));
    observer.observe(document.getElementById("ui"), {
      attributes: true,
      characterData: true,
      childList: true,
      subtree: true,
    });
    await new Promise((resolve) => setTimeout(resolve, 1000));
    observer.disconnect();
    return seen;
  });
  expect(changes).toBe(0);
});
