import { readFileSync } from "node:fs";
import { expect, test as base } from "@playwright/test";

export { expect };

export const budgets = JSON.parse(readFileSync(new URL("budgets.json", import.meta.url), "utf8"));

export function report(name, value, budget, unit) {
  console.log(`${name}: ${value.toFixed(1)} ${unit} (budget ${budget} ${unit})`);
}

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

/** Writes a save in which these houses are won and this equipment is owned, the way the game stores it. */
function saveOf(won, owned) {
  const houses = Object.fromEntries(won.map((id) => [id, { completed: true, best_collapse_percent: 100 }]));
  const text = JSON.stringify({ version: 1, data: { houses, loadout: owned } });
  let sum = 0x811c9dc5;
  for (const byte of new TextEncoder().encode(text)) {
    sum = Math.imul(sum ^ byte, 0x01000193);
  }
  return `${(sum >>> 0).toString(16).padStart(8, "0")} ${text}`;
}

/**
 * Sends every draw call without anything in it. Test machines have no graphics card, so the
 * processor would draw the picture. That can take all its cores, and the game then waits for them.
 */
const drawNothing = (page) =>
  page.addInitScript(() => {
    const gl = WebGL2RenderingContext.prototype;
    // The place of the number of corners or copies in the arguments.
    const counts = { drawArrays: 2, drawElements: 1, drawArraysInstanced: 3, drawElementsInstanced: 4 };
    for (const [name, place] of Object.entries(counts)) {
      const original = gl[name];
      gl[name] = function (...values) {
        values[place] = 0;
        return original.apply(this, values);
      };
    }
  });

/**
 * Opens the page and starts a house, the way a player with a keyboard would. A house after the
 * first one only opens when the ones before it are in `won`. `owned` holds the levels of equipment,
 * such as `{ sonar: 2 }`. The picture stays empty without `draw`.
 *
 * A headless browser draws only 10 to 30 frames a second while a page holds the mouse, whatever
 * the page does. So the game only gets hold of it in tests about that. Without it, the mouse still
 * works while it is over the page.
 */
export async function startHouse(page, { holdMouse = false, house = "Garden shed", won = [], owned = {}, draw = false } = {}) {
  if (!draw) {
    await drawNothing(page);
  }
  if (!holdMouse) {
    await page.addInitScript(() => {
      Element.prototype.requestPointerLock = () => {};
    });
  }
  if (won.length > 0 || Object.keys(owned).length > 0) {
    await page.addInitScript((save) => localStorage.setItem("mole-up.progress", save), saveOf(won, owned));
  }
  await page.goto("./");
  await page.getByRole("button", { name: "Pick a house" }).press("Enter");
  await page.getByRole("button", { name: house }).press("Enter");
  await expect.poll(() => state(page)).toMatchObject({ house: true, paused: false });
  if (holdMouse) {
    await page.waitForFunction(() => document.pointerLockElement !== null);
  }
}

/**
 * Times the game's own work in every frame, in `window.frameWork`. It does not cover the graphics
 * card.
 *
 * The game is told that each frame takes a sixtieth of a second. On a slower machine it would run
 * several steps of the simulation in each frame to catch up. The limits are for a PC that keeps up.
 */
export const timeFrames = (page) =>
  page.addInitScript(() => {
    window.frameWork = [];
    const original = window.requestAnimationFrame.bind(window);
    let now = 0;
    window.requestAnimationFrame = (callback) =>
      original(() => {
        now += 1000 / 60;
        const start = performance.now();
        callback(now);
        window.frameWork.push(performance.now() - start);
      });
  });

/** Checks the frames since `timeFrames` against the limits. */
export async function checkFrameWork(page, name) {
  const frames = await page.evaluate(() => window.frameWork);
  frames.sort((a, b) => a - b);
  const p95 = frames[Math.floor(frames.length * 0.95)];
  const slowest = frames[frames.length - 1];
  report(`${name}, 95% of frames under`, p95, budgets.frameWorkP95Ms, "ms");
  report(`${name}, slowest`, slowest, budgets.frameWorkMaxMs, "ms");
  expect(p95).toBeLessThan(budgets.frameWorkP95Ms);
  expect(slowest).toBeLessThan(budgets.frameWorkMaxMs);
}
