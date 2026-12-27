import { useEffect, useState } from "react"

export type Theme = "system" | "light" | "dark"
const KEY = "maski.theme"
const listeners = new Set<(t: Theme) => void>()
const media = matchMedia("(prefers-color-scheme: dark)")

const saved = (): Theme => (localStorage.getItem(KEY) as Theme | null) ?? "system"
const apply = (t: Theme) => document.documentElement.classList.toggle("dark", t === "dark" || (t === "system" && media.matches))

export function startTheme() {
  apply(saved())
  media.addEventListener("change", () => apply(saved()))
}

export function useTheme(): [Theme, (t: Theme) => void] {
  const [theme, set] = useState(saved)
  useEffect(() => {
    listeners.add(set)
    return () => void listeners.delete(set)
  }, [])
  return [
    theme,
    (t) => {
      localStorage.setItem(KEY, t)
      apply(t)
      for (const l of listeners) l(t)
    },
  ]
}
