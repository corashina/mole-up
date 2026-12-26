import { expect, startFight, state, test } from "./fixtures.js";

const button = (page, name) => page.locator(".layer:not(.behind)").getByRole("button", { name });
const open = (page) => page.mouse.click(400, 300, { button: "right" });

test("the right mouse button explains the tools, and the fight waits", async ({ page }) => {
  await startFight(page, { tools: { catapult: 1, plane: 1 } });
  await open(page);
  const arsenal = page.locator(".tools-window");
  // Rocks and the two tools stand in the row, as in the fight.
  await expect(arsenal.locator(".place")).toHaveCount(3);
  await expect(arsenal.locator(".about-tool")).toContainText("Rocks");
  await expect.poll(() => state(page)).toMatchObject({ paused: true });
  const { steps } = await state(page);
  await page.waitForTimeout(300);
  expect((await state(page)).steps, "the world stands still").toBe(steps);

  // The card tells what the tool under the mouse does.
  await button(page, /^Piano by plane/).hover();
  await expect(arsenal.locator(".about-tool")).toContainText("from the sky");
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
