import { expect, test as base } from "@playwright/test";

export { expect };

/** Every test fails on a page error. A test that causes one on purpose empties the list. */
export const test = base.extend({
  problems: [
    async ({ page }, use) => {
      const problems = [];
      page.on("pageerror", (error) => problems.push(String(error)));
      page.on("requestfailed", (request) => problems.push(`failed: ${request.url()}`));
      page.on("console", (message) => {
        // Chromium reports wrong WebGL calls as warnings.
        if (message.type() === "error" || /GL_INVALID|WebGL: INVALID/.test(message.text())) {
          problems.push(message.text());
        }
      });
      await use(problems);
      expect(problems).toEqual([]);
    },
    { auto: true },
  ],
});

/** What the game says about itself. */
export const state = (page) => page.evaluate(() => window.gameState());

/** Opens the page and starts the first house, the way a player with a keyboard would. */
export async function startHouse(page) {
  await page.goto("./");
  await page.getByRole("button", { name: "Pick a house" }).press("Enter");
  await page.getByRole("button", { name: "Garden shed" }).press("Enter");
  await expect.poll(() => state(page)).toMatchObject({ house: true, paused: false });
  await page.waitForFunction(() => document.pointerLockElement !== null);
}
