import { defineConfig } from "@playwright/test";

const port = 8123;

const PLAYED_EVERYWHERE = ["journey.spec.js"];

export default defineConfig({
  testDir: ".",
  globalSetup: "./warm-up.js",
  timeout: 15_000,
  // Tests that run side by side would slow each other down and spoil the timings.
  workers: 1,
  forbidOnly: Boolean(process.env.CI),
  reporter: process.env.CI ? [["list"], ["html", { open: "never" }]] : "list",
  use: {
    baseURL: `http://127.0.0.1:${port}/`,
    // Test machines have no graphics card, and a small picture is quick to draw without one.
    viewport: { width: 640, height: 360 },
    screenshot: "only-on-failure",
  },
  projects: [
    {
      name: "chromium",
      use: {
        browserName: "chromium",
        launchOptions: {
          args: [
            // Chromium draws WebGL2 on the processor.
            "--use-angle=swiftshader",
            "--enable-unsafe-swiftshader",
            // The next frame starts at once, not with the next picture of a screen. A test with
            // `steadyFrames` then plays a fight in half the time. The work in a frame stays the same.
            "--disable-frame-rate-limit",
            "--disable-gpu-vsync",
          ],
        },
      },
    },
    // The other browsers play the game. Only Chromium can measure the speed limits.
    {
      name: "firefox",
      testMatch: PLAYED_EVERYWHERE,
      use: {
        browserName: "firefox",
        // Without this, Firefox refuses WebGL on a machine that has no graphics card.
        launchOptions: { firefoxUserPrefs: { "webgl.force-enabled": true } },
      },
    },
    { name: "webkit", testMatch: PLAYED_EVERYWHERE, use: { browserName: "webkit" } },
  ],
  webServer: {
    command: `cargo xtask serve wars_app ${port}`,
    url: `http://127.0.0.1:${port}/`,
    timeout: 120_000,
    reuseExistingServer: false,
  },
});
