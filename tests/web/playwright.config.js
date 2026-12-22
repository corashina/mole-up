import { defineConfig } from "@playwright/test";

const port = 8123;

export default defineConfig({
  testDir: ".",
  timeout: 15_000,
  // Tests that run side by side would slow each other down and spoil the timings.
  workers: 1,
  forbidOnly: Boolean(process.env.CI),
  reporter: process.env.CI ? [["list"], ["html", { open: "never" }]] : "list",
  use: {
    baseURL: `http://127.0.0.1:${port}/`,
    // Test machines have no graphics card. A small picture keeps the tests quick there, and the
    // limits are about the processor's work, which is the same for every size.
    viewport: { width: 640, height: 360 },
    screenshot: "only-on-failure",
    launchOptions: {
      // Chromium draws WebGL2 on the processor.
      args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
    },
  },
  webServer: {
    command: `cargo xtask serve mole_app ${port}`,
    url: `http://127.0.0.1:${port}/`,
    timeout: 120_000,
    reuseExistingServer: false,
  },
});
