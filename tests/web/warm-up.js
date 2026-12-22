import * as playwright from "@playwright/test";

/** Starts each installed browser once. On a fresh machine that can take longer than a test may. */
export default async function warmUp() {
  for (const name of ["chromium", "firefox", "webkit"]) {
    // A test that needs a missing browser says so itself, and how to install it.
    const browser = await playwright[name].launch().catch(() => null);
    if (browser) {
      const page = await browser.newPage();
      await page.goto("about:blank");
      await browser.close();
    }
  }
}
