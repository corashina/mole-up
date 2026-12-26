import {
  PROGRESS,
  budgets,
  drawNothing,
  expect,
  look,
  saveOf,
  state,
  test,
} from "./fixtures.js";

const button = (page, name) => page.locator(".layer:not(.behind)").getByRole("button", { name });

async function openFreePlay(page, save) {
  await drawNothing(page);
  await page.addInitScript(
    ([key, save]) => {
      Element.prototype.requestPointerLock = () => {};
      localStorage.getItem(key) ?? localStorage.setItem(key, save);
    },
    [PROGRESS, save],
  );
  await page.goto("./");
  await button(page, "Free play").click();
}

test("free play opens the last house, with any tool and free calls", async ({ page }) => {
  const save = saveOf([], { money: 7 });
  await openFreePlay(page, save);
  await expect(page.locator(".lot")).toHaveCount(10);
  await expect(page.locator(".lot[aria-disabled]")).toHaveCount(0);
  await button(page, "Grand mansion").click();
  // Everything comes along, but the garden has room for five machines.
  const machines = page.locator(".tile[aria-pressed]");
  await expect(page.locator(".tile")).toHaveCount(39);
  await expect(machines).toHaveCount(9);
  await expect(page.locator(".tile[aria-pressed=true]")).toHaveCount(5);
  await expect(button(page, "Shop")).toHaveCount(0);
  const packed = (id) => page.locator(`.tile[data-id=${id}]`);
  // The first tool is close up already. A click shows another one, and the button there packs it.
  await button(page, "Catapult: Leave at home").click();
  await packed("laser").click();
  await button(page, "Laser: Take along").click();
  const sky = button(page, "Northern lights");
  await sky.click();
  await expect(sky).toHaveAttribute("aria-current", "true");
  // The game acts on a click in its next frame, so a reload must not come before that.
  await expect(packed("laser")).toHaveAttribute("aria-pressed", "true");

  // Both choices are still there after a reload.
  await page.reload();
  await button(page, "Free play").click();
  await button(page, "Grand mansion").click();
  await expect(packed("laser")).toHaveAttribute("aria-pressed", "true");
  await expect(packed("catapult")).toHaveAttribute("aria-pressed", "false");
  await expect(sky).toHaveAttribute("aria-current", "true");

  await button(page, "Start the fight").click();
  await expect.poll(() => state(page)).toMatchObject({ house: true, coins: 0 });
  await page.mouse.click(400, 300, { button: "right" });
  const tools = page.locator(".tools-window").locator(".place, .tile, .member, .stock");
  await expect(tools).toHaveCount(37);
  // A click there would move the mouse, and so turn the player.
  await button(page, /^Wrecking ball/).press("Enter");
  await expect.poll(() => state(page)).toMatchObject({ phone: true, paused: false });
  await look(page, 0, 0.1);
  const phone = page.locator(".advice");
  await expect(phone).toContainText("Hit it there");
  await page.mouse.down();
  await expect(phone).toContainText(/Lands in|Hard at work/);
  await page.mouse.up();
  // Five machines in each garden, and things in the air.
  expect((await state(page)).draw_calls).toBeLessThanOrEqual(budgets.drawCalls);

  const saved = await page.evaluate((key) => localStorage.getItem(key), PROGRESS);
  expect(saved, "the real progress stays as it was").toBe(save);
  await page.keyboard.press("Escape");
  await button(page, "Leave this fight").click();
  await button(page, "Leave this fight").click();
  await button(page, "Back").click();
  await button(page, "Pick a house").click();
  await expect(page.locator(".lot:not([aria-disabled])")).toHaveCount(1);
  await expect(page.locator(".coins")).toContainText("7");
});
