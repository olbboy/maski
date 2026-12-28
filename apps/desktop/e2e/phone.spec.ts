import { expect, SCREENS, test } from "./test.ts"

test("nothing is cut off sideways and every control is big enough for a thumb", async ({ page, lived }) => {
  test.slow()
  void lived
  const small: string[] = []
  for (const s of SCREENS) {
    await page.goto(`/#/${s}`)
    await expect(page.locator("[data-slot=skeleton]")).toHaveCount(0, { timeout: 15_000 })
    const over = await page.locator("main").evaluate((m) => [m.scrollWidth - m.clientWidth, document.documentElement.scrollWidth - innerWidth])
    expect(over, s).toEqual([0, 0])
    small.push(
      ...(await page.evaluate((name) => {
        const out: string[] = []
        for (const el of document.querySelectorAll("button, [role=tab], [role=combobox], input:not([type=file]):not([type=checkbox])")) {
          const b = (el.closest("[data-slot=input-group], label") ?? el).getBoundingClientRect()
          // One pixel is the size of something only screen readers and the keyboard reach.
          if (b.width > 1 && b.height > 1 && (b.height < 40 || b.width < 40)) out.push(`${name}: ${el.textContent?.slice(0, 30) || el.getAttribute("aria-label")} ${Math.round(b.width)}×${Math.round(b.height)}`)
        }
        return out
      }, s)),
    )
  }
  expect([...new Set(small)]).toEqual([])
})

test("the list opens a skill full screen and the back link returns", async ({ page, lived }) => {
  void lived
  await page.goto("/")
  await page.getByRole("link", { name: "Kho", exact: true }).click()
  await expect(page.getByRole("searchbox", { name: "Tìm trong kho" })).toBeVisible()
  await page.getByRole("link", { name: /soat-ma/ }).click()
  await expect(page.getByRole("heading", { level: 1, name: "soat-ma" })).toBeVisible()
  await expect(page.getByRole("searchbox", { name: "Tìm trong kho" })).toBeHidden()
  await page.getByRole("link", { name: "Kho skill" }).click()
  await expect(page.getByRole("searchbox", { name: "Tìm trong kho" })).toBeVisible()
  await page.getByRole("button", { name: "Thêm" }).click()
  await page.getByRole("menuitem", { name: "Lịch sử" }).click()
  await expect(page.getByRole("heading", { level: 1, name: "Lịch sử" })).toBeVisible()
})

test("the board shows masks next to the names without scrolling sideways", async ({ page, lived }) => {
  void lived
  await page.goto("/#/ma-tran")
  await expect(page.getByRole("columnheader", { name: "Claude Code" })).toBeInViewport({ ratio: 0.95 })
  await expect(page.getByRole("columnheader", { name: "Codex" })).toBeInViewport({ ratio: 0.95 })
})

test("every mask is painted, and two contents of one skill get two faces", async ({ page, lived }) => {
  void lived
  await page.goto("/#/kho/viet-commit/ban")
  const masks = page.getByRole("listitem").locator("canvas")
  await expect(masks.first()).toBeVisible()
  await expect
    .poll(() =>
      masks.evaluateAll((all) => {
        const faces = (all as HTMLCanvasElement[]).map((c) => {
          const { data } = (c.getContext("2d") as CanvasRenderingContext2D).getImageData(0, 0, c.width, c.height)
          return data.some((v) => v > 0) ? c.toDataURL() : ""
        })
        return !faces.includes("") && new Set(faces).size > 1
      }),
    )
    .toBe(true)
})
