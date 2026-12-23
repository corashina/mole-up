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

/** Writes a save in which these houses are won, the way the game stores it. */
export function saveOf(won, others = {}) {
  const houses = Object.fromEntries(won.map((id) => [id, { completed: true, best_collapse_percent: 100 }]));
  const text = JSON.stringify({ version: 1, data: { houses, ...others } });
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
export const drawNothing = (page) =>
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
 * first one only opens when the ones before it are in `won`. `loadout` holds the levels of equipment,
 * such as `{ sonar: 2 }`. The picture stays empty without `draw`.
 *
 * A headless browser draws only 10 to 30 frames a second while a page holds the mouse, whatever
 * the page does. So the game only gets hold of it in tests about that. Without it, the mouse still
 * works while it is over the page.
 */
export async function startHouse(page, { holdMouse = false, house = "Garden shed", won = [], loadout = {}, draw = false } = {}) {
  if (!draw) {
    await drawNothing(page);
  }
  if (!holdMouse) {
    await page.addInitScript(() => {
      Element.prototype.requestPointerLock = () => {};
    });
  }
  if (won.length > 0 || Object.keys(loadout).length > 0) {
    await page.addInitScript((save) => localStorage.setItem("mole-up.progress", save), saveOf(won, { loadout }));
  }
  await page.goto("./");
  await page.getByRole("button", { name: "Pick a house" }).press("Enter");
  // The menu acts on the button that the arrow keys or the mouse chose, not on any other with the focus.
  await page.getByRole("button", { name: house }).click();
  await expect.poll(() => state(page)).toMatchObject({ house: true, paused: false });
  if (holdMouse) {
    await page.waitForFunction(() => document.pointerLockElement !== null);
  }
}

/**
 * Tells the game that each frame takes a sixtieth of a second. On a slower machine it would run
 * several steps of the simulation in each frame to catch up. The limits are for a PC that keeps up.
 */
export const steadyFrames = (page) =>
  page.addInitScript(() => {
    const original = window.requestAnimationFrame.bind(window);
    let now = 0;
    window.requestAnimationFrame = (callback) =>
      original(() => {
        now += 1000 / 60;
        callback(now);
      });
  });

/** Starts to time the frames. Do not wait once per frame after this, or those waits count too. */
export const startTiming = (page) =>
  page.context().browser().startTracing(page, { categories: ["-*", "devtools.timeline"] });

/**
 * Checks the frames since `startTiming` against the limits.
 *
 * It counts the time that the processor worked on the game's frame. The clock would also count the
 * time in which other programs had the processor, and on GitHub's machines that doubled the result.
 * It covers neither the graphics card nor waiting for it.
 */
export async function checkFrameWork(page, name) {
  const { traceEvents } = JSON.parse(await page.context().browser().stopTracing());
  const frames = traceEvents.filter((event) => event.name === "FireAnimationFrame" && event.ph === "X");
  expect(frames.length, "enough frames to judge").toBeGreaterThan(100);
  const { p95, slowest } = summary(frames.map((frame) => frame.tdur / 1000));
  const clock = summary(frames.map((frame) => frame.dur / 1000));
  report(`${name}, 95% of frames under`, p95, budgets.frameWorkP95Ms, "ms");
  report(`${name}, slowest`, slowest, budgets.frameWorkMaxMs, "ms");
  console.log(`${name}, by the clock: ${clock.p95.toFixed(1)} ms, slowest ${clock.slowest.toFixed(1)} ms`);
  expect(p95).toBeLessThan(budgets.frameWorkP95Ms);
  expect(slowest).toBeLessThan(budgets.frameWorkMaxMs);
}

function summary(times) {
  times.sort((a, b) => a - b);
  return { p95: times[Math.floor(times.length * 0.95)], slowest: times[times.length - 1] };
}

/** Points to dig to, one after the other: down beside the shed, then under its pads. */
const UNDER_SHED = [
  [-3.5, -1.2, 5.0],
  [-2.4, -1.0, 1.9],
  [0.0, -1.0, 1.9],
  [2.4, -1.0, 1.9],
  [2.4, -1.0, -1.9],
  [0.0, -1.0, -1.9],
  [-2.4, -1.0, -1.9],
];

/** Digs under the whole garden shed, so that it falls. The shed must have been started. */
export async function digUnderShed(page) {
  await page.mouse.move(320, 180);
  await page.mouse.down();
  await page.keyboard.down("KeyW");

  // Steers with mouse movement, as a player does.
  const reached = await page.evaluate(async (route) => {
    const pixelsPerRadian = 1 / 0.0023;
    let reached = 0;
    for (const target of route) {
      const giveUp = window.gameState().steps + 8 * 60;
      while (window.gameState().steps < giveUp) {
        const { mole, yaw, pitch, steps } = window.gameState();
        const [x, y, z] = target.map((value, axis) => value - mole[axis]);
        if (Math.hypot(x, y, z) < 0.6) {
          reached += 1;
          break;
        }
        const turn = Math.atan2(x, -z) - yaw;
        const shortest = Math.atan2(Math.sin(turn), Math.cos(turn));
        const tilt = Math.atan2(y, Math.hypot(x, z)) - pitch;
        window.dispatchEvent(
          new MouseEvent("mousemove", {
            movementX: Math.round(shortest * pixelsPerRadian),
            movementY: Math.round(-tilt * pixelsPerRadian),
          }),
        );
        // The game follows the mouse once in each frame.
        while (window.gameState().steps === steps) {
          await new Promise((resolve) => setTimeout(resolve, 5));
        }
      }
    }
    return reached;
  }, UNDER_SHED);
  expect(reached, "the mole reaches every point").toBe(UNDER_SHED.length);
  await page.mouse.up();
  await page.keyboard.up("KeyW");
}
