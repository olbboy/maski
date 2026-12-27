import AxeBuilder from "@axe-core/playwright"
import { expect, SCREENS, test } from "./test.ts"

for (const colorScheme of ["light", "dark"] as const) {
  test(`every screen passes the accessibility rules, ${colorScheme}`, async ({ page, lived }) => {
    test.slow()
    void lived
    await page.emulateMedia({ colorScheme, reducedMotion: "reduce" })
    const found: string[] = []
    const look = async (name: string) => {
      const r = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa", "best-practice"]).analyze()
      for (const v of r.violations) found.push(`${name}: ${v.id} ×${v.nodes.length} ${v.nodes[0]?.html.slice(0, 140)}`)
    }
    for (const s of SCREENS) {
      await page.goto(`/#/${s}`)
      await expect(page.getByRole("heading", { level: 1 }).last()).toBeVisible()
      await expect(page.locator("[data-slot=skeleton]")).toHaveCount(0, { timeout: 15_000 })
      await look(s || "tong-quan")
    }
    await page.goto("/#/kho/viet-commit")
    await page.getByRole("button", { name: "Triển khai", exact: true }).click()
    await page.getByRole("checkbox", { name: "Gemini CLI" }).click()
    await expect(page.getByText("Sẽ thay đổi")).toBeVisible()
    await look("tấm triển khai")
    await page.keyboard.press("Escape")
    await page.goto("/#/kho/bang-gia")
    await page.getByRole("button", { name: "Xem chỗ sửa" }).click()
    await expect(page.getByRole("dialog").getByText("SKILL.md")).toBeVisible()
    await look("hộp sửa tay")
    expect(found).toEqual([])
  })
}

test("hostile and extreme skill text stays inside its box and runs nothing", async ({ page, fresh }) => {
  const long = "mot-ten-rat-dai-khong-co-khoang-trang-nao-de-ngat-dong-va-con-dai-hon-nua"
  fresh.files.skill(".claude", long, `"<img src=x onerror=window.hit=1> ${"dài ".repeat(280)}"`, `<script>window.hit=1</script>\n\n[bấm](javascript:window.hit=1)\n\n![ảnh](https://example.com/theo-doi.png)\n\n${"x".repeat(4000)}\n\n| a | b |\n|---|---|\n| ${"w".repeat(300)} | 2 |`)
  fresh.files.skill(".claude", "zz-khong-mo-ta", '""', "")
  for (let i = 0; i < 500; i++) fresh.files.skill(".codex", `nhieu-${String(i).padStart(3, "0")}`, "Dùng khi đo danh sách dài", `Bản ${i}`)
  await fresh.call("scan")
  const outside: string[] = []
  page.on("request", (r) => /example\.com/.test(r.url()) && outside.push(r.url()))
  for (const s of ["", `kho/${long}`, `kho/${long}/noi-dung`, "kho/zz-khong-mo-ta", "ma-tran", "kiem-tra"]) {
    await page.goto(`/#/${s}`)
    await expect(page.locator("[data-slot=skeleton]")).toHaveCount(0, { timeout: 15_000 })
    const over = await page.locator("main").evaluate((m) => [m.scrollWidth - m.clientWidth, document.documentElement.scrollWidth - innerWidth])
    expect(over, s).toEqual([0, 0])
  }
  expect(await page.evaluate(() => (window as { hit?: number }).hit)).toBeUndefined()
  expect(outside).toEqual([])
  await page.goto("/#/kho")
  expect(await page.locator("section[aria-label='Danh sách skill'] li").count()).toBeLessThan(60)
})

test("a core that cannot be reached is explained, with a way to try again", async ({ page, fresh }) => {
  await page.route("**/api/overview", (r) => r.abort())
  await page.goto("/")
  await expect(page.getByRole("alert")).toBeVisible()
  await page.unroute("**/api/overview")
  void fresh
  await page.getByRole("button", { name: "Thử lại" }).click()
  await expect(page.getByRole("button", { name: /^Ghi nhận/ })).toBeVisible()
})
