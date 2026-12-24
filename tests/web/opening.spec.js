// How a fight begins: a scene, then behind the house, and nobody attacks before both are ready.
import { attack, expect, skipScene, startFight, state, test } from "./fixtures.js";

test("a scene shows how the war begins, and the battle starts with the first attack", async ({ page }) => {
  test.setTimeout(90_000);
  await startFight(page, { from: "scene", tools: { catapult: 1 } });
  const scene = page.locator(".opening");
  await expect(scene).toContainText("A quiet street");
  await expect(page.locator(".fight"), "only the scene is on the screen").toBeHidden();
  await expect(scene).toContainText("This means war!", { timeout: 60_000 });
  await expect(scene).toBeHidden({ timeout: 30_000 });
  const { you, yours, shed } = await state(page);
  expect(you[2], "behind the house").toBeGreaterThan(17);
  expect(shed.length, "the catapult waits in the shed").toBe(1);
  expect(yours, "a broken window is no damage yet").toBeLessThan(0.02);
  await expect(page.locator(".get-ready")).toContainText(/The battle starts in \d+ s/);
  expect(await state(page)).toMatchObject({ truce: true });
  await attack(page, 0.001, 20);
  await expect.poll(() => state(page)).toMatchObject({ truce: false });
});

test("a key ends the scene and does nothing else", async ({ page }) => {
  await startFight(page, { from: "scene" });
  await skipScene(page);
  await page.waitForTimeout(200);
  expect(await state(page)).toMatchObject({ jump: false, fire: false, moves: false, truce: true });
});
