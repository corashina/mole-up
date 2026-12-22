import { chromium } from "@playwright/test";

/** Starts the browser once. On a fresh machine that can take longer than a test may. */
export default async function warmUp() {
  const browser = await chromium.launch();
  const page = await browser.newPage();
  await page.goto("about:blank");
  await browser.close();
}
