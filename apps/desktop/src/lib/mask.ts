/** A release digest always produces the same face, so two versions can be told apart at a glance. */

export type Face = {
  /** Which drawing: brows, eyes and pattern. */
  template: number
  ground: string
  pattern: string
  line: string
  accent: string
  /** Which forehead mark, if any. */
  mark: number | null
}

/** Drawings on the sheet made by art/pack-masks.py. */
export const TEMPLATES = 24
export const MARKS = 9

// Pigments of tuồng faces. They identify a version; they never mean good or bad.
const INK = "#17130f"
const GOLD = "#e4aa2c"
const GROUNDS = ["#c5321f", "#f1e9da", "#26272d", "#2e7a59", "#2c5ea6", GOLD, "#e5a0a2", "#6a3862", "#62a5a3", "#9ba5aa", "#da7033", "#b4d2b3", "#1d3355", "#7b3d22", "#a9c6dd", "#7f8f3a"]
const PATTERNS = ["#f5eedf", "#b92c1c", GOLD, "#1f5c46", "#234a86", "#5b2c54", "#bcd8ba", "#eab0ae"]
const ACCENTS = [GOLD, "#c5321f", "#f5eedf", "#1f5c46", "#234a86"]

const channel = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
const luminance = (hex: string) => {
  const at = (i: number) => channel(Number.parseInt(hex.slice(i, i + 2), 16) / 255)
  return 0.2126 * at(1) + 0.7152 * at(3) + 0.0722 * at(5)
}
export function contrast(a: string, b: string) {
  const [x, y] = [luminance(a), luminance(b)]
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
}

/** For every ground, only the paints that stand out from it. */
const SCHEMES = GROUNDS.map((ground) => {
  const clear = (paint: string) => contrast(ground, paint) > 1.9
  return { ground, line: clear(INK) ? INK : GOLD, patterns: PATTERNS.filter(clear), accents: ACCENTS.filter(clear) }
})

export function face(digest: string): Face {
  const byte = (i: number) => Number.parseInt(digest.slice(i * 2, i * 2 + 2), 16) || 0
  const number = (i: number) => (byte(i) << 8) | byte(i + 10)
  const pick = <T>(list: readonly T[], i: number) => list[number(i) % list.length] as T
  const { ground, line, patterns, accents } = pick(SCHEMES, 1)
  const mark = number(4) % (MARKS + 1)
  return { template: number(0) % TEMPLATES, ground, pattern: pick(patterns, 2), line, accent: pick(accents, 3), mark: mark === MARKS ? null : mark }
}
