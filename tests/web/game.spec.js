import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import {
  budgets,
  checkFrameWork,
  expect,
  report,
  startFight,
  startTiming,
  state,
  steadyFrames,
  test,
} from "./fixtures.js";

const dist = fileURLToPath(new URL("../../dist/wars_app/", import.meta.url));

/** Waits until the game reports its first drawn frame, and returns when that was. */
async function firstFrame(page) {
  const mark = await page.waitForFunction(
    () => performance.getEntriesByName("wars:first-frame")[0]?.startTime,
  );
  return mark.jsonValue();
}

/** Reads one pixel high up in the middle of the picture. */
function pixel(page) {
  return page.evaluate(
    () =>
      new Promise((resolve) => {
        requestAnimationFrame(() => {
          const gl = document.getElementById("game").getContext("webgl2");
          const { drawingBufferWidth: width, drawingBufferHeight: height } = gl;
          const rgba = new Uint8Array(4);
          gl.readPixels(width >> 1, Math.floor(height * 0.95), 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, rgba);
          resolve([...rgba]);
        });
      }),
  );
}

/** Waits until the game has run this many more steps. */
async function runs(page, more, timeout = 30_000) {
  const { steps } = await state(page);
  await expect.poll(async () => (await state(page)).steps, { timeout }).toBeGreaterThan(steps + more);
}

test("the game draws the garden and keeps running", async ({ page }) => {
  // The processor draws this picture. GitHub's Windows machine sometimes needs over two seconds
  // for each one, and the game runs at most four steps for each. This test measures no speed.
  test.setTimeout(150_000);
  await page.setViewportSize({ width: 320, height: 180 });
  await startFight(page, { draw: true });
  await page.waitForFunction(() => window.gameState().drawn);
  const [red, green, blue, alpha] = await pixel(page);
  expect(alpha, "the canvas was drawn").toBe(255);
  expect(blue, "the sky is blue").toBeGreaterThan(green);
  expect(green, "the sky is blue").toBeGreaterThan(red);

  await runs(page, 60, 75_000);
  // A stopped loop would keep showing the sky.
  await page.evaluate(() => window.dispatchEvent(new MouseEvent("mousemove", { movementY: 400 })));
  await expect
    .poll(
      async () => {
        const [, green, blue] = await pixel(page);
        return green - blue;
      },
      { message: "the player looks down at the grass", timeout: 30_000 },
    )
    .toBeGreaterThan(0);
  await expect(page.locator("#problem")).toBeHidden();
});

test("the page never shines through the picture", async ({ page }) => {
  await page.goto("./");
  // It did in clouds of dust, and made them glow white.
  const opaque = () => {
    const canvas = document.getElementById("game");
    return canvas.getContext("webgl2").getContextAttributes().alpha === false;
  };
  // The first to ask for the context decides how it is, so wait for the game.
  await page.waitForFunction(() => performance.getEntriesByName("wars:first-frame").length > 0);
  expect(await page.evaluate(opaque)).toBe(true);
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
  await page.mouse.click(5, 5);
  const steps = () => page.evaluate(() => window.gameState().steps);
  const before = await steps();
  await expect.poll(steps).toBeGreaterThan(before);
  await expect(page.locator("#problem")).toBeHidden();
});

test("a browser that cannot start the sound is not asked again in every frame", async ({ page }) => {
  await page.addInitScript(() => {
    window.asked = 0;
    // Firefox behaves like this on a computer without a sound device.
    AudioContext.prototype.resume = () => {
      window.asked += 1;
      return new Promise(() => {});
    };
  });
  await page.goto("./");
  await firstFrame(page);
  await page.mouse.click(5, 5);
  await page.waitForTimeout(1000);
  const asked = await page.evaluate(() => window.asked);
  expect(asked).toBeGreaterThan(0);
  expect(asked).toBeLessThan(5);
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
  await page.setViewportSize({ width: 1280, height: 720 });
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
  await steadyFrames(page);
  await startFight(page);
  await page.waitForFunction(() => window.gameState().drawn);
  await startTiming(page);
  await runs(page, 120);
  await checkFrameWork(page, "frame work");
});

test("a paused fight draws nothing, and goes on afterwards", async ({ page }) => {
  await page.addInitScript(() => {
    window.draws = 0;
    const gl = WebGL2RenderingContext.prototype;
    const original = gl.drawElements;
    gl.drawElements = function (...values) {
      window.draws += 1;
      return original.apply(this, values);
    };
  });
  await startFight(page);
  await page.waitForFunction(() => window.gameState().drawn);
  /** Counts the draw calls of the next frames. */
  const draws = () =>
    page.evaluate(async () => {
      const frame = () => new Promise((resolve) => requestAnimationFrame(resolve));
      await frame();
      await frame();
      const before = window.draws;
      for (let i = 0; i < 10; i += 1) {
        await frame();
      }
      return window.draws - before;
    });
  await page.keyboard.press("Escape");
  await expect.poll(() => state(page)).toMatchObject({ paused: true });
  expect(await draws(), "the last picture stays").toBe(0);
  // A new size empties the canvas.
  const before = await page.evaluate(() => window.draws);
  await page.setViewportSize({ width: 600, height: 340 });
  await expect.poll(() => page.evaluate(() => window.draws)).toBeGreaterThan(before);
  await expect.poll(draws).toBe(0);
  await page.getByRole("button", { name: "Back to the fight" }).click();
  await expect.poll(() => state(page)).toMatchObject({ paused: false });
  expect(await draws()).toBeGreaterThan(0);
});
