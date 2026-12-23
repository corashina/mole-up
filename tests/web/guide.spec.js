import { drawNothing, expect, startHouse, state, test } from "./fixtures.js";

const card = (page) => page.locator(".tip");

/** Moves the mouse the way a hand does, so that the view turns right and down. */
const look = (page, right, down) =>
  page.evaluate(
    ([movementX, movementY]) => window.dispatchEvent(new MouseEvent("mousemove", { movementX, movementY })),
    [right, down],
  );

async function walk(page) {
  await page.keyboard.down("KeyW");
  await look(page, 300, 0);
}

test("a new player learns to walk and then to dig, and is not told twice", async ({ page }) => {
  test.setTimeout(60_000);
  await startHouse(page);
  await expect(card(page)).toContainText("Walk with W A S D");
  await walk(page);
  await expect(card(page)).toContainText("Then hold Left mouse and W to dig.");
  await expect(card(page).locator(".way")).toBeHidden();

  await page.mouse.move(320, 250);
  await page.mouse.down();
  await look(page, 0, 450);
  await expect(card(page)).toContainText("Get under the house");
  await expect(card(page).locator(".way")).toContainText(/\d+ m/);
  await page.mouse.up();
  await page.keyboard.up("KeyW");

  await page.reload();
  await page.getByRole("button", { name: "Pick a house" }).click();
  await page.getByRole("button", { name: "Garden shed" }).click();
  await expect(card(page)).toContainText("Get under the house");
});

test("the card names the keys that the player chose, and the settings turn it off", async ({ page }) => {
  await drawNothing(page);
  await page.goto("./");
  const settings = async () => {
    await page.getByRole("button", { name: "Settings" }).click();
  };
  await settings();
  await page.getByRole("button", { name: /Walk forward/ }).click();
  await page.keyboard.press("KeyT");
  await page.getByRole("button", { name: "Back", exact: true }).click();
  await page.evaluate(() => (Element.prototype.requestPointerLock = () => {}));
  await page.getByRole("button", { name: "Pick a house" }).click();
  await page.getByRole("button", { name: "Garden shed" }).click();
  await expect(card(page)).toContainText("Walk with T A S D");

  await page.keyboard.press("Escape");
  await settings();
  await page.getByRole("switch", { name: "Hints for new players" }).click();
  await page.getByRole("button", { name: "Back", exact: true }).click();
  await page.getByRole("button", { name: "Keep digging" }).click();
  await expect.poll(() => state(page)).toMatchObject({ paused: false });
  await expect(card(page)).toBeHidden();
});

test("the homeowner is introduced, and a raised broom is announced in words", async ({ page }) => {
  test.setTimeout(120_000);
  await startHouse(page, { house: "Holiday cabin", won: ["garden_shed"] });
  await expect(card(page)).toContainText("New here: the homeowner");
  await expect(page.locator(".caption[data-urgent]")).toContainText("A broom goes up", { timeout: 90_000 });
});
