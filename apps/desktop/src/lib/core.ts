import type { AgentInfo } from "@/bindings/AgentInfo"
import type { Attestation } from "@/bindings/Attestation"
import type { Audit } from "@/bindings/Audit"
import type { Board } from "@/bindings/Board"
import type { BundleFile } from "@/bindings/BundleFile"
import type { CheckResult } from "@/bindings/CheckResult"
import type { Deployment } from "@/bindings/Deployment"
import type { FileDiff } from "@/bindings/FileDiff"
import type { FileText } from "@/bindings/FileText"
import type { LockImport } from "@/bindings/LockImport"
import type { MergePreview } from "@/bindings/MergePreview"
import type { Overview } from "@/bindings/Overview"
import type { ParsedEvidence } from "@/bindings/ParsedEvidence"
import type { Plan } from "@/bindings/Plan"
import type { Project } from "@/bindings/Project"
import type { Release } from "@/bindings/Release"
import type { RemoteListing } from "@/bindings/RemoteListing"
import type { Settings } from "@/bindings/Settings"
import type { SkillDetail } from "@/bindings/SkillDetail"
import type { SkillRow } from "@/bindings/SkillRow"
import type { SkillSet } from "@/bindings/SkillSet"
import type { Source } from "@/bindings/Source"
import type { Trial } from "@/bindings/Trial"

/** What each core method returns. Names match `crates/maski-core/src/api.rs`. */
export type Methods = {
  scan: number
  overview: Overview
  skills: SkillRow[]
  skill: SkillDetail
  board: Board
  agents: AgentInfo[]
  audit: Audit
  "content.files": BundleFile[]
  "content.text": FileText
  "content.diff": FileDiff[]
  adopt: number
  "release.edit": Release
  attest: Attestation
  "attest.delete": null
  "attest.version": string | null
  "evidence.read": ParsedEvidence
  "drift.resolve": null
  hold: null
  plan: Plan
  deploy: Deployment
  "deploy.retryRestore": Deployment
  "deploy.settle": Deployment
  history: Deployment[]
  rollback: Deployment
  sources: Source[]
  "source.browse": RemoteListing
  "source.import": Release[]
  "source.check": CheckResult[]
  "source.delete": null
  "merge.preview": MergePreview
  "merge.save": Release
  trials: Trial[]
  trial: Trial
  "trial.create": Trial
  "trial.run": Trial
  "trial.cancel": null
  "trial.delete": null
  projects: Project[]
  "projects.suggest": string[]
  "project.add": Project
  "project.remove": null
  "project.exportLock": string
  "project.importLock": LockImport
  sets: SkillSet[]
  "set.save": null
  "set.delete": null
  settings: Settings
  "settings.save": null
  about: { version: string; data: string; home: string; platform: string }
}

export class CoreError extends Error {
  constructor(
    readonly code: string,
    readonly detail: string,
  ) {
    super(`${code}: ${detail}`)
  }
}

export const inApp = "__TAURI_INTERNALS__" in window

const asError = (e: unknown) => {
  const x = e as { code?: string; detail?: string }
  return new CoreError(x?.code ?? "app.unreachable", x?.detail ?? String(e))
}

export async function core<M extends keyof Methods>(method: M, params: object = {}): Promise<Methods[M]> {
  if (inApp) {
    const { invoke } = await import("@tauri-apps/api/core")
    return invoke<Methods[M]>("core", { method, params }).catch((e) => Promise.reject(asError(e)))
  }
  const res = await fetch(`/api/${method}`, {
    method: "POST",
    headers: { "content-type": "application/json", "x-maski": "1" },
    body: JSON.stringify(params),
  }).catch((e) => Promise.reject(asError(e)))
  const body = await res.json().catch(() => null)
  if (!res.ok) throw asError(body)
  return body as Methods[M]
}

/** Folder picker. In a plain browser there is none, so the path is typed. */
export async function pickFolder(title: string): Promise<string | null> {
  if (!inApp) return window.prompt(title)
  const { open } = await import("@tauri-apps/plugin-dialog")
  return open({ directory: true, title })
}

export async function reveal(path: string) {
  if (!inApp) return navigator.clipboard.writeText(path)
  const { revealItemInDir } = await import("@tauri-apps/plugin-opener")
  return revealItemInDir(path)
}
