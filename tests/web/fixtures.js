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
      page.on("requestfailed", (request) => problems.push(`failed: ${request.url()}, ${request.failure()?.errorText}`));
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

/** The first house of the game, and where the browser keeps the progress. */
export const FIRST = "Garden shed";
export const PROGRESS = "neighbor-wars.progress";

/** What the game says about itself. */
export const state = (page) => page.evaluate(() => window.gameState());

/** Writes a save in which these houses are won, the way the game stores it. */
export function saveOf(won, others = {}) {
  const houses = Object.fromEntries(won.map((id) => [id, { completed: true, best_collapse_percent: 100 }]));
  const text = JSON.stringify({ version: 3, data: { houses, ...others } });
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
 * Opens the page and starts a fight, the way a player with a keyboard would. A house after the
 * first one only opens when the ones before it are in `won`. `tools` holds the level of each tool that
 * the player has bought, such as `{ plane: 1 }`. The picture stays empty without `draw`.
 *
 * The game gets a fight ready while the player reads about the neighbour. `atOnce` leaves it no time
 * for that.
 *
 * A headless browser draws only 10 to 30 frames a second while a page holds the mouse, whatever
 * the page does. So the game only gets hold of it in tests about that. Without it, the mouse still
 * works while it is over the page.
 */
export async function startFight(
  page,
  { holdMouse = false, house = FIRST, won = [], tools = {}, draw = false, atOnce = false } = {},
) {
  if (!draw) {
    await drawNothing(page);
  }
  if (!holdMouse) {
    await page.addInitScript(() => {
      Element.prototype.requestPointerLock = () => {};
    });
  }
  if (won.length > 0 || Object.keys(tools).length > 0) {
    // Runs again after a reload, and must not undo what the game has saved.
    await page.addInitScript(
      ([key, save]) => localStorage.getItem(key) ?? localStorage.setItem(key, save),
      [PROGRESS, saveOf(won, { tools })],
    );
  }
  await page.goto("./");
  await page.getByRole("button", { name: "Pick a house" }).press("Enter");
  // The menu acts on the button that the arrow keys or the mouse chose, not on any other with the focus.
  if (atOnce) {
    await clickAll(page, [house, "Start the fight"]);
  } else {
    await page.getByRole("button", { name: house }).click();
    await page.getByRole("button", { name: "Start the fight" }).click();
  }
  await expect.poll(() => state(page)).toMatchObject({ house: true, paused: false });
  if (holdMouse) {
    await page.waitForFunction(() => document.pointerLockElement !== null);
  }
}

/** Clicks buttons one after the other in a single frame. */
export const clickAll = (page, names) =>
  page.evaluate((names) => {
    for (const name of names) {
      [...document.querySelectorAll("button")].findLast((button) => button.textContent.includes(name)).click();
    }
  }, names);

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

/**
 * For `test.use` in a file whose tests all have `steadyFrames`. The next frame then starts at once and
 * does not wait for the next picture of a screen, so a fight takes less time. The work in a frame
 * stays the same. In other tests the many frames only keep the processor from the game.
 */
export const NO_FRAME_LIMIT = {
  launchOptions: ({ launchOptions }, use) =>
    use({ ...launchOptions, args: [...launchOptions.args, "--disable-frame-rate-limit", "--disable-gpu-vsync"] }),
};

/**
 * Runs a fight as fast as the machine can, until somebody has won. Each frame claims to be so long
 * that the game takes as many steps as it does at most. Only for tests that measure no time.
 */
export const hurry = (page) =>
  page.addInitScript(() => {
    const original = window.requestAnimationFrame.bind(window);
    let now = 0;
    window.requestAnimationFrame = (callback) => {
      const hurries = window.gameState?.().winner === null;
      const frame = () => {
        now += hurries ? 1000 / 15 : 1000 / 60;
        callback(now);
      };
      return hurries ? setTimeout(frame) : original(frame);
    };
  });

/** Starts to time the frames. Do not wait once per frame after this, or those waits count too. */
export const startTiming = (page) =>
  page.context().browser().startTracing(page, { categories: ["-*", "devtools.timeline"] });

/**
 * Checks the frames since `startTiming` against the limits.
 *
 * It counts the time that the processor worked on the game's frame. The clock would also count the
 * time in which other programs had the processor, and on GitHub's machines that doubled the result.
 * It covers neither the graphics card nor waiting for it. `attack` notes how many draw calls a frame
 * made at most.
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
  const calls = await page.evaluate(() => window.mostDrawCalls);
  if (calls) {
    report(`${name}, most draw calls`, calls, budgets.drawCalls, "calls");
    expect(calls).toBeLessThanOrEqual(budgets.drawCalls);
  }
}

function summary(times) {
  times.sort((a, b) => a - b);
  return { p95: times[Math.floor(times.length * 0.95)], slowest: times[times.length - 1] };
}

/** Turns the player by moving the mouse. Both angles are in radians, to the right and up. */
export const look = (page, right, up) =>
  page.evaluate(
    ([right, up, pixels]) =>
      window.dispatchEvent(new MouseEvent("mousemove", { movementX: right * pixels, movementY: -up * pixels })),
    [right, up, PIXELS_PER_RADIAN],
  );
const PIXELS_PER_RADIAN = 1 / 0.0023;

/**
 * Throws rocks at the neighbour's house, and calls the plane whenever there are coins for it, if the
 * player has bought it. Goes on until
 * `enough` of that house is down, from 0 to 1, or the fight is over. Aims with the mouse and holds the
 * button, as a player does. With `person` it aims at the neighbour, until they lie on the ground.
 */
export async function attack(page, enough = 1, seconds = 600, person = false) {
  await page.evaluate(
    async ([enough, pixels, last, key, person]) => {
      const has = (tool) => new RegExp(`"${tool}":[1-9]`).test(localStorage.getItem(key) ?? "");
      const phones = has("plane");
      // The row has the order of the shop, where only the catapult comes before the plane.
      const phone = has("catapult") ? "Digit2" : "Digit1";
      const now = () => {
        const state = window.gameState();
        window.mostDrawCalls = Math.max(window.mostDrawCalls ?? 0, state.draw_calls);
        return state;
      };
      const steps = async (count) => {
        const until = now().steps + count;
        while (now().steps < until) {
          await new Promise((resolve) => setTimeout(resolve, 4));
        }
      };
      const button = (type) => window.dispatchEvent(new MouseEvent(type, { button: 0 }));
      const press = async (code) => {
        window.dispatchEvent(new KeyboardEvent("keydown", { code }));
        await steps(2);
        window.dispatchEvent(new KeyboardEvent("keyup", { code }));
      };
      const turnTo = async (yaw, pitch) => {
        const at = now();
        const turn = Math.atan2(Math.sin(yaw - at.yaw), Math.cos(yaw - at.yaw));
        const movement = { movementX: Math.round(turn * pixels), movementY: Math.round((at.pitch - pitch) * pixels) };
        window.dispatchEvent(new MouseEvent("mousemove", movement));
        await steps(2);
      };
      const goOn = () => now().winner === null && now().theirs < enough && now().steps < last && !(person && now().limp > 0);
      for (let turn = 0; goOn(); turn += 1) {
        if (now().down > 0) {
          await steps(20);
          continue;
        }
        const { you, coins, neighbour } = now();
        const calls = phones && coins >= 100 && !person;
        // Goes over the whole front, three rocks at each spot.
        const spot = Math.floor(turn / 3);
        const x = person ? neighbour[0] : -4.5 + ((spot * 3.7) % 9);
        // The house gets lower while it falls, so the plane must aim lower too.
        const house = calls ? [7.2 - 6 * now().theirs, -10] : [[1.4, -8], [4.2, -8], [6.6, -9.4]][spot % 3];
        const [y, z] = person ? [1.1, neighbour[2]] : house;
        const [right, up, ahead] = [x - you[0], y - you[1] - 1.6, -(z - you[2])];
        const far = Math.hypot(right, ahead);
        // The flat one of the two throws that hit, at full power.
        const [speed, gravity] = [15.5, 11];
        const root = speed ** 4 - gravity * (gravity * far * far + 2 * up * speed * speed);
        const pitch = Math.atan2(speed * speed - Math.sqrt(Math.max(root, 0)), gravity * far);
        await press(calls ? phone : "KeyQ");
        await turnTo(Math.atan2(right, ahead), calls ? Math.atan2(up, far) : pitch);
        button("mousedown");
        await steps(calls ? 3 : 58);
        button("mouseup");
        await steps(calls ? 30 : 24);
      }
    },
    [enough, PIXELS_PER_RADIAN, (await state(page)).steps + seconds * 60, PROGRESS, person],
  );
}

/**
 * Walks in the player's garden to the place that `find` picks from the state, until the feet are no
 * more than `near` metres away. Picks it again all the time, because things come and go.
 */
export async function walkTo(page, find, near) {
  await page.evaluate(
    async ([find, near]) => {
      const pick = new Function("state", `return (${find})(state)`);
      const send = (type, code) => window.dispatchEvent(new KeyboardEvent(type, { code }));
      const held = new Set();
      const hold = (code, down) => {
        if (down !== held.has(code)) {
          held[down ? "add" : "delete"](code);
          send(down ? "keydown" : "keyup", code);
        }
      };
      for (;;) {
        const state = window.gameState();
        const goal = pick(state);
        const [x, z] = goal ? [goal[0] - state.you[0], goal[2] - state.you[2]] : [0, 0];
        if (!goal || Math.hypot(x, z) < near) {
          break;
        }
        // To the right and ahead, as the player looks.
        const [sin, cos] = [Math.sin(state.yaw), Math.cos(state.yaw)];
        const [right, ahead] = [x * cos + z * sin, x * sin - z * cos];
        hold("KeyD", right > 0.15);
        hold("KeyA", right < -0.15);
        hold("KeyW", ahead > 0.15);
        hold("KeyS", ahead < -0.15);
        await new Promise((resolve) => setTimeout(resolve, 4));
      }
      [...held].forEach((code) => hold(code, false));
    },
    [find.toString(), near],
  );
}
