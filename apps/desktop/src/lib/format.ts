export const num = (n: number) => n.toLocaleString("vi-VN")
export const percent = (n: number) => `${Math.round(n * 100)}%`
export const bytes = (n: number) =>
  n < 1024 ? `${n} B` : n < 1024 ** 2 ? `${num(Math.round(n / 1024))} KB` : `${num(Math.round(n / 1024 ** 2))} MB`
export const short = (digest: string) => digest.slice(0, 7)

const DAY = 86_400_000
export function when(iso: string): string {
  const d = new Date(iso)
  const time = d.toLocaleTimeString("vi-VN", { hour: "2-digit", minute: "2-digit" })
  const midnight = new Date().setHours(0, 0, 0, 0)
  if (d.getTime() >= midnight) return `hôm nay ${time}`
  if (d.getTime() >= midnight - DAY) return `hôm qua ${time}`
  const sameYear = d.getFullYear() === new Date().getFullYear()
  return d.toLocaleDateString("vi-VN", { day: "numeric", month: "numeric", year: sameYear ? undefined : "numeric" })
}

/** Shortens paths under the home folder the way a shell does. */
export const tilde = (path: string, home?: string) => (home && path.startsWith(home) ? `~${path.slice(home.length)}` : path)

/** Matches without caring about Vietnamese marks, so "kiem tra" finds "kiểm tra". */
export const plain = (s: string) =>
  s.normalize("NFD").replace(/\p{M}/gu, "").replace(/đ/g, "d").replace(/Đ/g, "D").toLowerCase()
