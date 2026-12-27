import { useState } from "react"
import { toast } from "sonner"
import type { Release } from "@/bindings/Release"
import type { SkillDetail } from "@/bindings/SkillDetail"
import { DiffView } from "@/components/diff-view"
import { MergeDialog } from "@/components/merge-dialog"
import { State } from "@/components/page"
import { Button } from "@/components/ui/button"
import { RISK, rulesText } from "@/lib/copy"
import { useAct } from "@/lib/queries"
import { releaseName } from "@/lib/releases"
import { Content } from "@/pages/skill/content"

const rules = (r?: Release) => new Set((r?.risk.findings ?? []).filter((f) => !f.example).map((f) => f.rule))

/** Read what changed, then accept, reject, or combine with local edits. */
export function CandidateReview({ release: r, skill }: { release: Release; skill: SkillDetail }) {
  const [merge, setMerge] = useState(false)
  const parent = skill.releases.find((x) => x.id === r.parent)
  // The newest accepted version that is not simply the previous upstream one holds the user's edits.
  const mine = skill.releases.find((x) => x.status === "ready")
  const edited = !!mine && mine.id !== r.parent
  // Compared with what it follows, else with what is in use now, else shown whole.
  const base = parent ?? mine
  const added = [...rules(r)].filter((x) => !rules(base).has(x))
  const accept = useAct("release.edit", (x) => toast.success(x.status === "ready" ? "Đã nhận, giờ có thể thử và triển khai" : "Đã từ chối, sẽ không báo lại nội dung này"))
  return (
    <div className="mt-4 flex flex-col gap-4 sm:ml-[4.25rem]">
      <div className="flex flex-wrap gap-x-5 gap-y-1.5">
        <State tone={RISK[r.risk.level].tone}>{RISK[r.risk.level].label}</State>
        {added.length > 0 && <State tone="warn">{base ? "Mới so với bản trước" : "Cần đọc kỹ"}: {rulesText(added)}</State>}
        {r.risk.hosts.length > 0 && <span className="text-[0.8125rem] break-all text-muted-foreground">Nhắc tới {r.risk.hosts.slice(0, 4).join(", ")}</span>}
      </div>
      {base ? (
        <DiffView from={{ release: base.id }} to={{ release: r.id }} />
      ) : (
        <>
          <p className="text-sm text-muted-foreground">Đây là bản đầu tiên nên chưa có gì để so. Hãy đọc toàn bộ trước khi nhận.</p>
          <Content skill={skill} only={r.id} />
        </>
      )}
      <div className="flex flex-wrap gap-2">
        {edited && <Button onClick={() => setMerge(true)}>Trộn với {releaseName(mine)}</Button>}
        <Button variant={edited ? "outline" : "default"} disabled={accept.isPending} onClick={() => accept.mutate({ id: r.id, edit: { status: "ready" } })}>Nhận nguyên bản này</Button>
        <Button variant="ghost" disabled={accept.isPending} onClick={() => accept.mutate({ id: r.id, edit: { status: "rejected" } })}>Từ chối</Button>
      </div>
      {merge && mine && <MergeDialog mine={mine} theirs={r} close={() => setMerge(false)} />}
    </div>
  )
}
