import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { gzipSync } from "node:zlib";
import { expect, test } from "@playwright/test";

const budgets = JSON.parse(readFileSync(new URL("budgets.json", import.meta.url), "utf8"));
const dist = new URL("../../dist/mole_app/", import.meta.url).pathname;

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

test("the game starts and draws without errors", async ({ page }) => {
  const problems = [];
  page.on("pageerror", (error) => problems.push(String(error)));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(message.text());
  });
  page.on("requestfailed", (request) => problems.push(`failed: ${request.url()}`));

  await page.goto("./");
  await firstFrame(page);

  // The page behind the canvas has the same blue, so read the canvas itself.
  const pixel = await page.evaluate(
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
  expect(pixel[3], "the canvas was drawn").toBe(255);
  await expect(page.locator("#problem")).toBeHidden();
  expect(problems).toEqual([]);
});

test("a browser without WebGL2 gets a clear message", async ({ page }) => {
  await page.addInitScript(() => {
    HTMLCanvasElement.prototype.getContext = () => null;
  });
  await page.goto("./");
  await expect(page.locator("#problem")).toContainText("WebGL2");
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
  await page.waitForFunction(() => window.frameWork.length >= 200);

  const frames = await page.evaluate(() => window.frameWork.slice(20));
  frames.sort((a, b) => a - b);
  const p95 = frames[Math.floor(frames.length * 0.95)];
  const slowest = frames[frames.length - 1];
  report("frame work, 95% of frames under", p95, budgets.frameWorkP95Ms, "ms");
  report("frame work, slowest", slowest, budgets.frameWorkMaxMs, "ms");
  expect(p95).toBeLessThan(budgets.frameWorkP95Ms);
  expect(slowest).toBeLessThan(budgets.frameWorkMaxMs);
});
