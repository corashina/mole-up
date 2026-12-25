import { expect, startFight, state, test } from "./fixtures.js";

const button = (page, name) => page.locator(".layer:not(.behind)").getByRole("button", { name });
const open = (page) => page.mouse.click(400, 300, { button: "right" });

test("the right mouse button opens the arsenal, and the fight waits", async ({ page }) => {
  await startFight(page, { tools: { catapult: 1, plane: 1 } });
  await open(page);
  const arsenal = page.locator(".over-fight");
  await expect(arsenal).toContainText("Your arsenal");
  await expect(page.locator(".cell")).toHaveCount(4);
  await expect.poll(() => state(page)).toMatchObject({ paused: true });
  const { steps } = await state(page);
  await page.waitForTimeout(300);
  expect((await state(page)).steps, "the world stands still").toBe(steps);

  // The strip tells what the tool under the mouse does.
  await button(page, /^Piano by plane/).hover();
  await expect(page.locator(".strip")).toContainText("from the sky");
  await button(page, /^Piano by plane/).click();
  await expect(arsenal).toHaveCount(0);
  await expect.poll(() => state(page)).toMatchObject({ phone: true, paused: false });

  // The same button closes it, and nothing has changed.
  await open(page);
  await expect(arsenal).toBeVisible();
  await open(page);
  await expect(arsenal).toHaveCount(0);
  await expect.poll(() => state(page)).toMatchObject({ phone: true, paused: false, fire: false });
});
