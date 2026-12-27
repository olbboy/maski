import type { Release } from "@/bindings/Release"

/** The name the user gave, or its number. */
export const releaseName = (r: { label: string | null; seq: number }) => r.label ?? `v${r.seq}`

/** Fetched from a repository and still needing a decision. One already merged from does not. */
export const isWaiting = (r: Release, all: Release[]) => r.status === "candidate" && !all.some((x) => x.origin.mergedFrom === r.id)

/** Versions the user has read, so they may be deployed or tried. */
export const isUsable = (r: Release) => r.status === "ready" || r.status === "snapshot"
