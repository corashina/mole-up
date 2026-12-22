import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { expect, test } from "./fixtures.js";

const budgets = JSON.parse(readFileSync(new URL("budgets.json", import.meta.url), "utf8"));
const dist = fileURLToPath(new URL("../../dist/mole_app/", import.meta.url));

/** Waits until the game reports its first drawn frame, and returns when that was. */
async function firstFrame(page) {
  const mark = await page.waitForFunction(
    () => performance.getEntriesByName("mole:first-frame")[0]?.startTime,
  );
  return mark.jsonValue();
}

function report(name, value, budget, unit) {
  console.log(`${name}: ${value.toFixed(1)} ${unit} (budget ${budget} ${unit})`);
}

/** Reads one pixel of the canvas. The page behind it has a similar blue. */
function pixel(page) {
  return page.evaluate(
    () =>
      new Promise((resolve) => {
        requestAnimationFrame(() => {
          const gl = document.getElementById("game").getContext("webgl2");
          const rgba = new Uint8Array(4);
          gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, rgba);
          resolve([...rgba]);
        });
      }),
  );
}

test("the game starts, draws and keeps running", async ({ page }) => {
  await page.goto("./");
  await firstFrame(page);
  const [red, green, blue, alpha] = await pixel(page);
  expect(alpha, "the canvas was drawn").toBe(255);
  expect(blue, "the sky is blue").toBeGreaterThan(green);
  expect(green, "the sky is blue").toBeGreaterThan(red);

  await page.waitForTimeout(3000);
  const later = await pixel(page);
  expect(later[3], "the canvas is still drawn").toBe(255);
  // The sky pulses with the simulation, so a stopped loop keeps one colour. Wait for a change
  // instead of comparing two fixed moments, which can land on the same colour of the pulse.
  await expect.poll(() => pixel(page), { message: "the picture moves" }).not.toEqual(later);
  await expect(page.locator("#problem")).toBeHidden();
});

test("a browser without WebGL2 gets a clear message", async ({ page, problems }) => {
  await page.addInitScript(() => {
    HTMLCanvasElement.prototype.getContext = () => null;
  });
  await page.goto("./");
  await expect(page.locator("#problem")).toContainText("WebGL2");
  expect(problems.splice(0).join()).toContain("WebGL2");
});

test("a graphics reset gets a clear message", async ({ page, problems }) => {
  await page.goto("./");
  await firstFrame(page);
  await page.evaluate(() => {
    const gl = document.getElementById("game").getContext("webgl2");
    gl.getExtension("WEBGL_lose_context").loseContext();
  });
  await expect(page.locator("#problem")).toContainText("graphics card was reset");
  problems.length = 0;
});

test("all sounds get ready soon after the start", async ({ page }) => {
  await page.goto("./");
  await firstFrame(page);
  await expect.poll(() => page.evaluate(() => window.gameState().sounds)).toBe(1);
});

test("a browser without sound still runs the game", async ({ page }) => {
  await page.addInitScript(() => {
    window.AudioContext = class {
      constructor() {
        throw new Error("no sound device");
      }
    };
  });
  await page.goto("./");
  await firstFrame(page);
  await page.locator("#game").click();
  const steps = () => page.evaluate(() => window.gameState().steps);
  const before = await steps();
  await expect.poll(steps).toBeGreaterThan(before);
  await expect(page.locator("#problem")).toBeHidden();
});

test("a very sharp screen does not multiply the drawing work", async ({ browser }) => {
  const page = await browser.newPage({
    viewport: { width: 1920, height: 1080 },
    deviceScaleFactor: 2,
  });
  await page.goto("./");
  await firstFrame(page);
  const pixels = await page.evaluate(() => {
    const canvas = document.getElementById("game");
    return canvas.width * canvas.height;
  });
  expect(pixels).toBeLessThanOrEqual(1920 * 1200);
  await page.close();
});

test("the download stays small", () => {
  const files = readdirSync(dist, { recursive: true, withFileTypes: true });
  const bytes = files
    .filter((file) => file.isFile())
    .map((file) => gzipSync(readFileSync(join(file.parentPath, file.name))).length)
    .reduce((sum, size) => sum + size, 0);
  report("download, compressed", bytes / 1024, budgets.downloadKB, "KB");
  expect(bytes / 1024).toBeLessThan(budgets.downloadKB);
});

test("the first frame appears quickly on ordinary broadband", async ({ page }) => {
  const devtools = await page.context().newCDPSession(page);
  await devtools.send("Network.emulateNetworkConditions", {
    offline: false,
    latency: 40,
    downloadThroughput: (25 * 1024 * 1024) / 8,
    uploadThroughput: (5 * 1024 * 1024) / 8,
  });
  await page.goto("./");
  const time = await firstFrame(page);
  report("first frame", time, budgets.firstFrameMs, "ms");
  expect(time).toBeLessThan(budgets.firstFrameMs);
});

test("each frame leaves time to spare", async ({ page }) => {
  // Times the game's own work in every frame. This works for any engine, because all of them
  // draw through requestAnimationFrame. It does not cover the graphics card.
  await page.addInitScript(() => {
    window.frameWork = [];
    const original = window.requestAnimationFrame.bind(window);
    window.requestAnimationFrame = (callback) =>
      original((time) => {
        const start = performance.now();
        callback(time);
        window.frameWork.push(performance.now() - start);
      });
  });
  await page.goto("./");
  await firstFrame(page);
  // By default Playwright checks once per frame, and its own work would be counted as the game's.
  await page.waitForFunction(() => window.frameWork.length >= 200, null, { polling: 100 });

  const frames = await page.evaluate(() => window.frameWork.slice(20));
  frames.sort((a, b) => a - b);
  const p95 = frames[Math.floor(frames.length * 0.95)];
  const slowest = frames[frames.length - 1];
  report("frame work, 95% of frames under", p95, budgets.frameWorkP95Ms, "ms");
  report("frame work, slowest", slowest, budgets.frameWorkMaxMs, "ms");
  expect(p95).toBeLessThan(budgets.frameWorkP95Ms);
  expect(slowest).toBeLessThan(budgets.frameWorkMaxMs);
});
