import { expect, startHouse, state, test } from "./fixtures.js";

// A small picture draws faster on the processor, so the homeowner gets there sooner.
test.use({ viewport: { width: 320, height: 180 } });

test("the homeowner catches a mole that stays on the lawn", async ({ page }) => {
  test.setTimeout(180_000);
  await startHouse(page, { house: "Holiday cabin", won: ["garden_shed"] });
  await page.waitForFunction(() => window.gameState().drawn);
  const start = await state(page);
  expect(start.hits_left).toBe(3);
  expect(start.guards).toHaveLength(1);

  await expect.poll(async () => (await state(page)).hits_left, { timeout: 90_000 }).toBeLessThan(3);
  expect((await state(page)).alertness).toBeGreaterThan(0.5);
  await expect(page.getByRole("button", { name: "Try this house again" })).toBeVisible({ timeout: 60_000 });

  await page.getByRole("button", { name: "Try this house again" }).press("Enter");
  await expect.poll(() => state(page)).toMatchObject({ hits_left: 3, paused: false });
});
