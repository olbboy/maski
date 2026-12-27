/** A release digest always produces the same face, so two versions can be told apart at a glance. */

export type Palette = { base: string; second: string; line: string; socket: string; accent: string }

const INK = "#17130f"
const RICE = "#f5eedf"

// Paint colours of tuồng faces. They identify a version; they never mean good or bad.
const PALETTES: Palette[] = [
  { base: "#c5321f", second: "#7f1812", line: INK, socket: RICE, accent: "#edb53c" },
  { base: "#f1e9da", second: "#d97b5a", line: INK, socket: "#fffdf6", accent: "#c5321f" },
  { base: "#2a2b31", second: "#e9e1cf", line: "#0b0b0d", socket: RICE, accent: "#d23f28" },
  { base: "#2e7a59", second: "#153f32", line: "#0d1512", socket: RICE, accent: "#e8603f" },
  { base: "#2c5ea6", second: "#142f59", line: "#0c111b", socket: RICE, accent: "#f1bb3d" },
  { base: "#e4aa2c", second: "#a94c18", line: INK, socket: "#fffaea", accent: "#1d594a" },
  { base: "#e5a0a2", second: "#b2334c", line: "#1d0f13", socket: "#fff6f0", accent: "#26559b" },
  { base: "#6a3862", second: "#341832", line: "#130a13", socket: RICE, accent: "#ebbd5e" },
  { base: "#62a5a3", second: "#184850", line: "#0b1517", socket: "#fbf6e8", accent: "#c5321f" },
  { base: "#9ba5aa", second: "#424d55", line: "#111518", socket: "#fbf8ef", accent: "#dda73f" },
  { base: "#da7033", second: "#74290f", line: INK, socket: "#fff7e8", accent: "#1f4d78" },
  { base: "#b4d2b3", second: "#2c6f53", line: "#0f1713", socket: "#fffdf2", accent: "#bf3a2a" },
]

/** Outer shape of the face, on a 64 × 76 board. */
export const FACES = [
  "M32 3C47 3 58 11 58.5 27C59 43 53 58 43 67C39 71 35 73 32 73C29 73 25 71 21 67C11 58 5 43 5.5 27C6 11 17 3 32 3Z",
  "M32 3C48 3 59 12 59 28C59 40 57 50 52 59C47 68 39 73 32 73C25 73 17 68 12 59C7 50 5 40 5 28C5 12 16 3 32 3Z",
  "M32 3C45 3 58 9 59 24C60 38 52 55 41 67C37 71.5 34 74 32 74C30 74 27 71.5 23 67C12 55 4 38 5 24C6 9 19 3 32 3Z",
] as const

// Everything below is the right half; the left half is its mirror image.
const CROWNS = [
  "",
  "M32 0H62V20C54 12 44 13 32 24Z",
  "M32 0H62V28C58 15 48 9 38 12C35 13 33 15 32 17Z",
  "M32 0H62V11C52 11 42 13 32 11Z",
  "M44 0H62V34C56 27 52 14 44 0Z",
]
const CHEEKS = [
  "M62 38C54 40 45 45 39 54C45 53 48 55 47 63C54 60 60 50 62 38Z",
  "M62 30C56 41 49 44 41 45C48 48 53 48 57 46C52 53 46 55 40 55C46 59 51 58 55 55C51 62 46 65 40 66L62 76Z",
  "M62 24C57 34 53 44 53 56C53 62 50 68 46 72H64Z",
  "M38 48C44 44 52 45 53 52C54 59 45 62 42 56C41 53 45 51 47 53C46 49 41 50 40 55C39 64 52 66 57 55C60 47 50 40 38 48Z",
  "M62 41L39 52L41 56L61 48ZM60 53L41 60L43 64L56 61Z",
  "M36 57C44 55 52 49 57 41C59 55 50 70 32 74V62C34 61 35 59 36 57Z",
]
const BROWS = [
  "M33.5 32C38 26 44 20 57 11C54 22 46 28 36 34Z",
  "M33.5 31C36 20 47 12 55 19C49 17.5 43 21 41 27C39.5 32 35.5 34 33.5 31Z",
  "M34 27C41 24 48 18 56 9C54 18 47 25 36 29ZM35 33C43 30 51 25 58 18C55 27 47 32 37 35Z",
  "M33.5 28L56 14L57.5 21L36 34Z",
  "M33.5 28C39 16 51 15 58 26C50 21 43 23 36 33Z",
  "M33.5 31C39 27 44 22 47 11C49 16 49 19 48 22C52 19 55 16 58 12C57 24 47 31 36 34Z",
]
const SOCKETS = [
  "M35.5 39C40 32 50 31 56 34.5C52 43 41 45 35.5 39Z",
  "M35.5 38C41 33 49 33.5 55 40C49 44.5 40 44 35.5 38Z",
  "M36 40C36 32.5 43 30 49 32C55 34 56 39 53 42C48 46.5 37 46.5 36 40Z",
  "M35 41C40 37 48 31 58 29C57 37 49 45 41 44C38 43.7 36 43 35 41Z",
]
const NOSES = [
  "M32 33C34.5 38 34.5 45 38 49C39 52 36 54 32 53.5Z",
  "M32 30L34 46C37 46 39.5 48.5 38.5 51.5C37.5 54 34 53 32 55Z",
  "M32 36C33.5 41 33 46 36.5 48C40 50 37 54.5 34 52.5L32 52Z",
]
const MARKS = [
  "M32 9C36 9 38 12 38 15.5C38 19 35.5 21.5 32 21.5Z",
  "M32 5C33 11 38 13 37 18C36.5 21.5 34 23 32 23Z",
  "M32 7L37.5 15L32 23Z",
  "M32 19C36 19 39 16 39.5 11C42 18 38 24 32 24Z",
  "M32 5C33.2 9 33.2 13 33.2 16C36 15 38 12 38.5 8C40.5 14 37 21 32 21.5Z",
  "M32 11C36.5 11 40 13 42 16C40 19 36.5 21 32 21Z",
  "",
]
const MOUTHS = [
  "M32 59.5C36 58.5 40 59 43.5 61.5C40 65 36 66 32 66Z",
  "M32 61C36 60 40 61 44 65.5C40 64.5 36 64 32 64.5Z",
  "M32 58.5C37 58.5 41 60 42 63C40 67 36 68 32 68Z",
  "M32 60.5C35 59.5 37.5 60.5 39 62.5C37 64.5 34.5 64.5 32 64.5Z",
]

export type Face = {
  shape: number
  palette: Palette
  crown: string
  cheek: string
  brow: string
  socket: string
  nose: string
  mark: string
  mouth: string
  teeth: boolean
}

export function face(digest: string): Face {
  const byte = (i: number) => Number.parseInt(digest.slice(i * 2, i * 2 + 2), 16) || 0
  const pick = <T>(list: readonly T[], i: number) => list[((byte(i) << 8) | byte(i + 10)) % list.length] as T
  return {
    shape: byte(0) % FACES.length,
    palette: pick(PALETTES, 1),
    crown: pick(CROWNS, 2),
    cheek: pick(CHEEKS, 3),
    brow: pick(BROWS, 4),
    socket: pick(SOCKETS, 5),
    nose: pick(NOSES, 6),
    mark: pick(MARKS, 7),
    mouth: pick(MOUTHS, 8),
    teeth: byte(9) % 3 === 0,
  }
}
