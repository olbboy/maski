import { useSyncExternalStore } from "react"

const read = () => window.location.hash.slice(1) || "/"
const watch = (f: () => void) => {
  window.addEventListener("hashchange", f)
  return () => window.removeEventListener("hashchange", f)
}

export const href = (...parts: string[]) => `#/${parts.map(encodeURIComponent).join("/")}`
export const go = (...parts: string[]) => {
  window.location.hash = href(...parts)
}

/** `#/kho/pdf/ban` → `["kho", "pdf", "ban"]` */
export function useRoute(): string[] {
  const hash = useSyncExternalStore(watch, read)
  return (hash.split("?")[0] as string).split("/").filter(Boolean).map(decodeURIComponent)
}

/** The part after `?`, used for a filter that a link can carry. */
export const useHashQuery = () => useSyncExternalStore(watch, read).split("?")[1] ?? ""
