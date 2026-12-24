// How a fight begins: a scene, then behind the house, and nobody attacks before both are ready.
import { attack, expect, skipScene, startFight, state, test } from "./fixtures.js";

const scene = (page) => page.locator(".opening");

test("a scene shows how the war begins, and then the player stands behind their house", async ({ page }) => {
  test.setTimeout(90_000);
  await startFight(page, { from: "scene" });
  await expect(scene(page)).toContainText("A quiet street");
  await expect(page.locator(".fight"), "only the scene is on the screen").toBeHidden();
  await expect(scene(page)).toContainText("Homeowner", { timeout: 30_000 });
  await expect(scene(page)).toContainText("This means war!", { timeout: 30_000 });
  await expect(scene(page)).toBeHidden({ timeout: 30_000 });
  await expect(page.locator(".fight")).toBeVisible();
  const { you, yours, shed, truce } = await state(page);
  expect(you[2], "behind the house").toBeGreaterThan(17);
  expect(shed.length, "the catapult waits in the shed").toBe(1);
  expect(truce).toBe(true);
  expect(yours, "a broken window is no damage yet").toBeLessThan(0.02);
});

test("any of three keys ends the scene, and does nothing else", async ({ page }) => {
  for (const key of ["Space", "KeyE", "mouse"]) {
    await startFight(page, { from: "scene" });
    await expect(scene(page)).toBeVisible();
    await (key === "mouse" ? page.mouse.click(400, 300) : page.keyboard.press(key));
    await expect.poll(() => state(page)).toMatchObject({ opening: false, moves: false });
    await page.waitForTimeout(200);
    expect(await state(page)).toMatchObject({ fire: false, act: false, truce: true });
  }
});

test("the battle begins with the first attack, and the second try has no scene", async ({ page }) => {
  test.setTimeout(90_000);
  await startFight(page, { from: "scene" });
  await skipScene(page);
  const sign = page.locator(".get-ready");
  await expect(sign).toContainText(/The battle starts in \d+ s/);
  await expect(sign).toContainText("Your machine is still in the shed");
  await attack(page, 0.001, 20);
  await expect.poll(() => state(page)).toMatchObject({ truce: false });
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Start again" }).click();
  await page.getByRole("button", { name: "Start again" }).last().click();
  await expect.poll(() => state(page)).toMatchObject({ paused: false, truce: true, theirs: 0 });
  expect(await state(page)).toMatchObject({ opening: false });
});
