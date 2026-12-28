/**
 * Colours the painted drawings. The sheets hold no colours, only what each spot is (ground, pattern, line,
 * eye white) and how light it is, so 24 drawings become a different face for every content.
 */
import marksUrl from "@/assets/masks/marks.webp"
import paintUrl from "@/assets/masks/paint.webp"
import shadeUrl from "@/assets/masks/shade.webp"
import type { Face } from "./mask"

/** Size of one drawing on the sheets. */
export const CELL = { w: 184, h: 240 }
const COLS = 6
const MARK = 72
/** Where the forehead mark goes, as shares of the drawing. */
const BROW = { x: 70 / 184, y: 34 / 240, w: 44 / 184, h: 44 / 240 }

type Box = { x: number; y: number; w: number; h: number }
type Rgb = readonly [number, number, number]
export type Cell = {
  w: number
  h: number
  /** Three bytes a pixel: pattern, line, eye white. */
  paint: Uint8ClampedArray
  /** Two bytes a pixel: light, where 128 is the plain colour, and how solid the mask is. */
  shade: Uint8ClampedArray
}
/** A forehead mark at its place on the mask: light and cover, two bytes a pixel. */
export type Mark = Box & { data: Uint8ClampedArray }

const EYE: Rgb = [251, 247, 236]
const WOOD: Rgb = [201, 160, 112]
const HOLLOW: Rgb = [58, 38, 24]

const rgb = (hex: string): Rgb => [1, 3, 5].map((i) => Number.parseInt(hex.slice(i, i + 2), 16)) as unknown as Rgb

/** Averages whole areas; browsers skip pixels when they shrink this much, and brows would flicker away. */
export function resample(src: Uint8ClampedArray, stride: number, from: Box, w: number, h: number, channels: number[]) {
  const n = channels.length
  const out = new Uint8ClampedArray(w * h * n)
  const [sx, sy] = [from.w / w, from.h / h]
  for (let y = 0; y < h; y++) {
    const y0 = y * sy
    const y1 = y0 + sy
    for (let x = 0; x < w; x++) {
      const x0 = x * sx
      const x1 = x0 + sx
      for (let c = 0; c < n; c++) {
        let sum = 0
        let area = 0
        for (let j = Math.floor(y0); j < y1; j++) {
          const high = Math.min(j + 1, y1) - Math.max(j, y0)
          for (let i = Math.floor(x0); i < x1; i++) {
            const part = high * (Math.min(i + 1, x1) - Math.max(i, x0))
            sum += part * (src[((Math.min(j, from.h - 1) + from.y) * stride + Math.min(i, from.w - 1) + from.x) * 4 + (channels[c] as number)] as number)
            area += part
          }
        }
        out[(y * w + x) * n + c] = sum / area
      }
    }
  }
  return out
}

/** The finished pixels. Without a face it is bare wood, with the drawing only sketched on. */
export function paint(cell: Cell, face: Face | null, mark?: Mark | null) {
  const { w, h } = cell
  const out = new Uint8ClampedArray(w * h * 4)
  const ground = face ? rgb(face.ground) : WOOD
  const pattern = face ? rgb(face.pattern) : WOOD
  const line = face ? rgb(face.line) : HOLLOW
  const eye = face ? EYE : HOLLOW
  const accent = face ? rgb(face.accent) : WOOD
  // A dark face gets a pale rim and a pale face a dark one, so both show on a light and on a dark page.
  const bright = (ground[0] * 2 + ground[1] * 7 + ground[2]) / 2550
  const [rim, rimShare] = bright < 0.25 ? [150, 0.6] : bright > 0.6 ? [70, 0.4] : [0, 0]
  const solid = (x: number, y: number) => (x < 0 || y < 0 || x >= w || y >= h ? 0 : (cell.shade[(y * w + x) * 2 + 1] as number))

  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = y * w + x
      const alpha = cell.shade[i * 2 + 1] as number
      if (!alpha) continue
      const p = ((cell.paint[i * 3] as number) / 255) * (face ? 1 : 0.55)
      const l = ((cell.paint[i * 3 + 1] as number) / 255) * (face ? 1 : 0.4)
      const e = (cell.paint[i * 3 + 2] as number) / 255
      let light = (cell.shade[i * 2] as number) / 128
      let m = 0
      if (mark && face && x >= mark.x && x < mark.x + mark.w && y >= mark.y && y < mark.y + mark.h) {
        const at = ((y - mark.y) * mark.w + x - mark.x) * 2
        m = (mark.data[at + 1] as number) / 255
        light += ((mark.data[at] as number) / 128 - light) * m
      }
      const grain = face ? 1 : 1 - 0.09 * Math.sin((x / w) * 46 + Math.sin((y / h) * 5 + (x / w) * 3) * 2.2) ** 6 - p * 0.16
      const edge = rimShare && Math.min(solid(x - 1, y), solid(x + 1, y), solid(x, y - 1), solid(x, y + 1)) < 128 ? rimShare : 0
      for (let c = 0; c < 3; c++) {
        let v = (ground[c] as number) + ((pattern[c] as number) - (ground[c] as number)) * p
        v += ((line[c] as number) - v) * l
        v += ((eye[c] as number) - v) * e
        v += ((accent[c] as number) - v) * m
        // Shade is softened a little: at full depth pale faces look dirty.
        v = light < 1 ? v * light ** 0.8 : v + (255 - v) * Math.min(light - 1, 1) * 0.7
        out[i * 4 + c] = (v + (rim - v) * edge) * grain
      }
      out[i * 4 + 3] = alpha
    }
  }
  return out
}

type Sheet = { data: Uint8ClampedArray; w: number }
let sheets: { paint: Sheet; shade: Sheet; marks: Sheet } | null = null
let loading: Promise<void> | null = null
const cells = new Map<string, Cell>()
const marks = new Map<string, Mark>()

async function read(url: string): Promise<Sheet> {
  const img = new Image()
  img.src = url
  await img.decode()
  const canvas = document.createElement("canvas")
  canvas.width = img.naturalWidth
  canvas.height = img.naturalHeight
  const pen = canvas.getContext("2d", { willReadFrequently: true }) as CanvasRenderingContext2D
  pen.drawImage(img, 0, 0)
  return { data: pen.getImageData(0, 0, canvas.width, canvas.height).data, w: canvas.width }
}

/** Loads the sheets once; they come with the app, so this takes a few milliseconds. */
export function loadMasks() {
  loading ??= Promise.all([read(paintUrl), read(shadeUrl), read(marksUrl)]).then(([p, s, m]) => {
    sheets = { paint: p, shade: s, marks: m }
  })
  return loading
}

/** Draws a mask at exactly this many pixels. False while the sheets are still loading. */
export function drawMask(canvas: HTMLCanvasElement, face: Face, bare: boolean, w: number, h: number) {
  if (!sheets) return false
  const key = `${face.template} ${w} ${h}`
  let cell = cells.get(key)
  if (!cell) {
    const from = { x: (face.template % COLS) * CELL.w, y: Math.floor(face.template / COLS) * CELL.h, ...CELL }
    cell = {
      w,
      h,
      paint: resample(sheets.paint.data, sheets.paint.w, from, w, h, [0, 1, 2]),
      shade: resample(sheets.shade.data, sheets.shade.w, from, w, h, [0, 1]),
    }
    cells.set(key, cell)
  }
  let mark: Mark | undefined
  if (face.mark !== null && !bare) {
    const id = `${face.mark} ${w} ${h}`
    mark = marks.get(id)
    if (!mark) {
      const at = { x: Math.round(BROW.x * w), y: Math.round(BROW.y * h), w: Math.max(3, Math.round(BROW.w * w)), h: Math.max(3, Math.round(BROW.h * h)) }
      mark = { ...at, data: resample(sheets.marks.data, sheets.marks.w, { x: face.mark * MARK, y: 0, w: MARK, h: MARK }, at.w, at.h, [0, 1]) }
      marks.set(id, mark)
    }
  }
  canvas.width = w
  canvas.height = h
  canvas.getContext("2d")?.putImageData(new ImageData(paint(cell, bare ? null : face, mark), w, h), 0, 0)
  return true
}
