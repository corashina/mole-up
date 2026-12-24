import { expect, startFight, state, test } from "./fixtures.js";

test("the pause menu goes on, starts again and leaves", async ({ page }) => {
  const choose = (name) => page.locator(".layer:not(.behind)").getByRole("button", { name }).click();
  const playing = () => expect.poll(() => state(page)).toMatchObject({ house: true, paused: false });
  await startFight(page);
  await expect(page.locator(".hud")).toContainText("0% of 70% down");

  await page.keyboard.press("Escape");
  await expect.poll(() => state(page)).toMatchObject({ house: true, paused: true });
  await choose("Back to the fight");
  await playing();

  await page.keyboard.press("Escape");
  await choose("Start again");
  await expect(page.getByText("Put both houses back up?")).toBeVisible();
  await choose("Start again");
  await playing();

  await page.keyboard.press("Escape");
  await choose("Leave this fight");
  await choose("Leave this fight");
  await expect.poll(() => state(page)).toMatchObject({ house: false, paused: false });
});
