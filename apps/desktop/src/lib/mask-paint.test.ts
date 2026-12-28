import { describe, expect, it } from "vitest"
import { type Cell, paint, resample } from "./mask-paint"
import type { Face } from "./mask"

const FACE: Face = { template: 0, ground: "#c80000", pattern: "#0000c8", line: "#000000", accent: "#00c800", mark: null }

/** One flat cell: how much pattern, line and eye white, how light, and how solid it is. */
const flat = (pattern: number, line: number, eye: number, light = 128, solid = 255, w = 8, h = 8): Cell => ({
  w,
  h,
  paint: new Uint8ClampedArray(w * h * 3).map((_, i) => [pattern, line, eye][i % 3] as number),
  shade: new Uint8ClampedArray(w * h * 2).map((_, i) => (i % 2 ? solid : light)),
})
const middle = (px: Uint8ClampedArray, w = 8, h = 8) => [...px.slice(((h >> 1) * w + (w >> 1)) * 4, ((h >> 1) * w + (w >> 1)) * 4 + 4)]

describe("paint", () => {
  it("uses the ground where nothing is painted", () => expect(middle(paint(flat(0, 0, 0), FACE))).toEqual([200, 0, 0, 255]))
  it("uses the pattern colour on the pattern", () => expect(middle(paint(flat(255, 0, 0), FACE))).toEqual([0, 0, 200, 255]))
  it("draws lines over the pattern", () => expect(middle(paint(flat(255, 255, 0), FACE))).toEqual([0, 0, 0, 255]))
  it("keeps the eyes pale whatever the ground is", () => {
    for (const v of middle(paint(flat(0, 0, 255), FACE)).slice(0, 3)) expect(v).toBeGreaterThan(220)
  })
  it("is darker in the shade and lighter in the light", () => {
    const red = (light: number) => middle(paint(flat(0, 0, 0, light), FACE))[0] as number
    expect(red(60)).toBeLessThan(red(128))
    expect(red(220)).toBeGreaterThan(red(128))
  })
  it("leaves the outside empty", () => expect(middle(paint(flat(0, 0, 0, 128, 0), FACE))[3]).toBe(0))
  it("shows no paint at all on bare wood", () => {
    const wood = middle(paint(flat(0, 0, 0), null))
    expect(wood).toEqual(middle(paint(flat(0, 0, 0), null)))
    expect(wood[0]).toBeGreaterThan(wood[2] as number)
    expect(middle(paint(flat(255, 0, 0), null))[2]).toBeLessThan(120)
  })
})

describe("resample", () => {
  it("averages every source pixel, so thin lines fade instead of vanishing", () => {
    const src = new Uint8ClampedArray(8 * 4 * 4)
    for (let y = 0; y < 4; y++) src[(y * 8 + 1) * 4] = 200
    // One lit column out of four lands in the left pixel of a 2 × 1 picture.
    expect([...resample(src, 8, { x: 0, y: 0, w: 8, h: 4 }, 2, 1, [0])]).toEqual([50, 0])
  })
  it("reads only its own cell of the sheet", () => {
    const src = new Uint8ClampedArray(4 * 2 * 4).fill(255, 0)
    for (let y = 0; y < 2; y++) for (let x = 2; x < 4; x++) src[(y * 4 + x) * 4] = 10
    expect([...resample(src, 4, { x: 2, y: 0, w: 2, h: 2 }, 1, 1, [0])]).toEqual([10])
  })
})
