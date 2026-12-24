import { attack, drawNothing, expect, FIRST, look, startFight, state, test } from "./fixtures.js";

const card = (page) => page.locator(".tip");

test("a new player learns to walk and then to throw, and is not told twice", async ({ page }) => {
  test.setTimeout(90_000);
  await startFight(page);
  await expect(card(page)).toContainText("Walk with W A S D");
  await expect(card(page).locator(".way")).toBeHidden();
  await page.keyboard.down("KeyW");
  await look(page, 0.6, 0);
  await expect(card(page)).toContainText("Throw a rock at their house");
  await page.keyboard.up("KeyW");
  await expect(card(page)).toContainText("Hold Left mouse and let go.");
  await expect(card(page).locator(".way")).toContainText(/\d+ m/);

  await attack(page, 0.001, 40);
  await expect(card(page)).toContainText("At 70% down, a house has lost.");

  await page.reload();
  await page.getByRole("button", { name: "Pick a house" }).click();
  await page.getByRole("button", { name: FIRST }).click();
  await page.getByRole("button", { name: "Start the fight" }).click();
  await expect(card(page)).toBeVisible();
  await expect(card(page)).not.toContainText(/Walk with|Throw a rock/);
});

test("the card names the keys that the player chose, and the settings turn it off", async ({ page }) => {
  await drawNothing(page);
  await page.goto("./");
  await page.getByRole("button", { name: "Settings" }).click();
  await page.getByRole("button", { name: "Keys" }).click();
  await page.getByRole("button", { name: /Walk forward/ }).click();
  await page.keyboard.press("KeyT");
  await page.getByRole("button", { name: "Back", exact: true }).click();
  await page.evaluate(() => (Element.prototype.requestPointerLock = () => {}));
  await page.getByRole("button", { name: "Pick a house" }).click();
  await page.getByRole("button", { name: FIRST }).click();
  await page.getByRole("button", { name: "Start the fight" }).click();
  await expect(card(page)).toContainText("Walk with T A S D");

  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Settings" }).click();
  await page.getByRole("button", { name: "Game" }).click();
  await page.getByRole("switch", { name: "Hints for new players" }).click();
  await page.getByRole("button", { name: "Back", exact: true }).click();
  await page.keyboard.press("Escape");
  await expect.poll(() => state(page)).toMatchObject({ paused: false });
  await expect(card(page)).toBeHidden();
});

test("the sounds of the fight are written on the screen for whoever wants them", async ({ page }) => {
  test.setTimeout(90_000);
  // In a low window the lines wait while a card is up.
  await page.setViewportSize({ width: 960, height: 600 });
  // They are off until the player wants them.
  await page.goto("./");
  await page.getByRole("button", { name: "Settings" }).click();
  await page.getByRole("switch", { name: "Warning sounds as text" }).click();
  await startFight(page);
  const lines = page.locator(".caption:not([hidden])");
  await expect(lines.filter({ hasText: /Their catapult creaks/ })).toBeVisible({ timeout: 80_000 });
  await expect(lines.filter({ hasText: /Their catapult creaks/ }).locator(".side")).not.toBeEmpty();
});

test("messages never lie on top of each other", async ({ page }) => {
  test.setTimeout(90_000);
  await startFight(page);
  await expect(card(page)).toBeVisible();
  await page.locator(".threat:not([hidden])").first().waitFor({ timeout: 80_000 });
  for (const [width, height] of [[1280, 720], [1024, 768], [800, 600], [640, 480]]) {
    await page.setViewportSize({ width, height });
    const overlaps = await page.evaluate(() => {
      const parts = ".score, .threat, .tip, .garden, .messages, .hands, .prompt";
      // Starts the movement of new messages again and holds it at its first moment, where a message
      // is farthest from its place.
      for (const message of document.querySelectorAll(".fight :is(.threat, .tip)")) {
        message.dataset.kick = message.dataset.kick === "a" ? "b" : "a";
        for (const movement of message.getAnimations()) {
          movement.pause();
          movement.currentTime = 0;
        }
      }
      const shown = [...document.querySelectorAll(`.fight :is(${parts})`)]
        .map((element) => [element.className, element.getBoundingClientRect()])
        .filter(([, box]) => box.width > 0 && box.height > 0);
      const meet = (a, b) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
      return shown.flatMap(([a, one], index) =>
        shown.slice(index + 1).flatMap(([b, other]) => (meet(one, other) ? [`${a} and ${b}`] : [])),
      );
    });
    expect(overlaps, `${width} by ${height}`).toEqual([]);
  }
});
