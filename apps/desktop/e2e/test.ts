import { test as base } from "@playwright/test"
import { liveIn } from "./lived-in.ts"
import { Machine } from "./machine.ts"

export { expect } from "@playwright/test"

/** Each test gets its own machine and its own core; `/api` calls from the page are sent there. */
export const test = base.extend<{ fresh: Machine; lived: Machine }>({
  fresh: async ({ page }, use) => {
    const m = await Machine.start()
    await connect(page, m)
    await use(m)
    // The page may still be asking when the test ends; its core is about to go away.
    await page.unrouteAll({ behavior: "ignoreErrors" })
    m.stop()
  },
  lived: async ({ page }, use) => {
    const m = await Machine.start()
    await liveIn(m)
    await connect(page, m)
    await use(m)
    // The page may still be asking when the test ends; its core is about to go away.
    await page.unrouteAll({ behavior: "ignoreErrors" })
    m.stop()
  },
})

export const connect = (page: import("@playwright/test").Page, m: Machine) =>
  page.route("**/api/**", async (r) => {
    // Answered here and not redirected, because WebKit refuses a redirect to another origin.
    const response = await fetch(m.url + new URL(r.request().url()).pathname, { method: "POST", headers: { "x-maski": "1", connection: "close" }, body: r.request().postData() })
    await r.fulfill({ status: response.status, contentType: "application/json", body: await response.text() })
  })

export const SCREENS = ["", "kho", "kho/viet-commit", "kho/viet-commit/ban", "kho/viet-commit/noi-dung", "kho/viet-commit/thu", "kho/doc-pdf/kiem-tra", "kho/don-bao-cao/ban", "ma-tran", "cap-nhat", "kiem-tra", "lich-su", "cai-dat"]
