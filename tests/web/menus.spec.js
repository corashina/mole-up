import { FIRST, expect, startFight, state, test } from "./fixtures.js";

test("the title leads to ten houses, and only the first is open", async ({ page }) => {
  await page.goto("./");
  await page.getByRole("button", { name: "Pick a house" }).click();
  await expect(page.locator(".lot")).toHaveCount(10);
  await expect(page.locator(".lot:not([aria-disabled])")).toContainText(FIRST);
});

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

test("a click at the very edge of a button counts", async ({ page }) => {
  await page.goto("./");
  const button = page.locator(".layer:not(.behind)").getByRole("button", { name: "Settings" });
  // A pressed button moves to the right and down, away from these two edges.
  for (const edge of ["top", "left"]) {
    await button.hover();
    const at = await button.evaluate((element, edge) => {
      const { left, top, width, height } = element.getBoundingClientRect();
      const point = (away) =>
        edge === "top" ? [left + width / 2, top + height / 2 - away] : [left + width / 2 - away, top + height / 2];
      let away = 0;
      while (document.elementFromPoint(...point(away + 1)) === element) away += 1;
      return point(away);
    }, edge);
    await page.mouse.move(...at);
    await page.mouse.down();
    await page.waitForTimeout(80);
    await page.mouse.up();
    await expect(button, `a click at the ${edge}`).toBeHidden();
    await page.keyboard.press("Escape");
  }
});

test("the displays leave the page alone while nothing changes", async ({ page }) => {
  await startFight(page);
  await page.waitForTimeout(500);
  const changes = await page.evaluate(async () => {
    let seen = 0;
    // The seconds until the battle starts do change.
    const counts = ({ target }) => (target.parentElement ?? target).closest(".get-ready");
    const observer = new MutationObserver((records) => (seen += records.filter((r) => !counts(r)).length));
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

test("Enter presses the button that has the focus", async ({ page }) => {
  await page.goto("./");
  // What a click does that ends beside the button, and what a screen reader does.
  await page.getByRole("button", { name: "Settings" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Mouse and comfort")).toBeVisible();
});
