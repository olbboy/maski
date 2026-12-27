import { describe, expect, it } from "vitest"
import { face } from "./mask"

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

describe("face", () => {
  it("is the same every time", () => expect(face(digest(7))).toEqual(face(digest(7))))

  it("differs between versions", () => {
    const faces = new Set(Array.from({ length: 1000 }, (_, i) => JSON.stringify(face(digest(i + 1)))))
    expect(faces.size).toBeGreaterThan(990)
  })

  it("survives a missing digest", () => expect(face("").palette.base).toMatch(/^#/))
})
