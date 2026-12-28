import { describe, expect, it } from "vitest"
import { contrast, face, TEMPLATES } from "./mask"

const digest = (n: number) => {
  // Small avalanche so neighbouring inputs look like unrelated digests.
  let x = (n * 2654435761) >>> 0
  let s = ""
  while (s.length < 64) {
    x = Math.imul(x ^ (x >>> 15), 2246822519) >>> 0
    x = (x ^ (x >>> 13)) >>> 0
    s += x.toString(16).padStart(8, "0")
  }
  return s
}
const faces = Array.from({ length: 1000 }, (_, i) => face(digest(i + 1)))

describe("face", () => {
  it("is the same every time", () => expect(face(digest(7))).toEqual(face(digest(7))))

  it("differs between versions", () => {
    expect(new Set(faces.map((f) => JSON.stringify(f))).size).toBeGreaterThan(990)
  })

  it("differs in what still shows at the smallest size: drawing, ground and pattern", () => {
    expect(new Set(faces.map((f) => [f.template, f.ground, f.pattern].join())).size).toBeGreaterThan(700)
  })

  it("uses every drawing", () => expect(new Set(faces.map((f) => f.template)).size).toBe(TEMPLATES))

  it("never paints a pattern or a forehead mark that sinks into the ground", () => {
    for (const f of faces) {
      expect(contrast(f.ground, f.pattern)).toBeGreaterThan(1.8)
      expect(contrast(f.ground, f.accent)).toBeGreaterThan(1.8)
      expect(contrast(f.ground, f.line)).toBeGreaterThan(1.8)
    }
  })

  it("survives a missing digest", () => expect(face("").ground).toMatch(/^#/))
})
