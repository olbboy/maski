import { EllipsisIcon } from "lucide-react"
import { useState } from "react"
import type { Release } from "@/bindings/Release"
import type { ReleaseEdit } from "@/bindings/ReleaseEdit"
import type { SkillDetail } from "@/bindings/SkillDetail"
import { CandidateReview } from "@/components/candidate-review"
import { useDeploy } from "@/components/deploy-sheet"
import { DiffView } from "@/components/diff-view"
import { Mask } from "@/components/mask"
import { Nothing, State } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from "@/components/ui/dropdown-menu"
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Textarea } from "@/components/ui/textarea"
import { agentName, STATUS } from "@/lib/copy"
import { short, tilde, when } from "@/lib/format"
import { useAct, useCore } from "@/lib/queries"
import { isUsable, isWaiting, releaseName } from "@/lib/releases"

function origin(r: Release, all: Release[], home?: string) {
  const o = r.origin
  if (o.kind === "git") return `Từ ${o.url?.replace("https://github.com/", "")}, commit ${o.commit?.slice(0, 7)}`
  if (o.kind === "merge") {
    const other = all.find((x) => x.id === o.mergedFrom)
    return `Trộn với ${other ? releaseName(other) : "bản nguồn"}`
  }
  if (o.kind === "kept") return "Giữ lại trước khi bị thay"
  return o.path ? `Ghi nhận từ ${tilde(o.path, home)}` : "Ghi nhận trên máy"
}

export function Versions({ skill }: { skill: SkillDetail }) {
  const about = useCore("about")
  const deploy = useDeploy()
  const [compare, setCompare] = useState<[Release, Release] | null>(null)
  const [edit, setEdit] = useState<Release | null>(null)
  const all = skill.releases
  if (all.length === 0) return <Nothing title="Chưa có bản nào trong kho">Bấm Ghi nhận ở trên. Maski chép lại nội dung đang có để sau này so sánh, triển khai và quay lui.</Nothing>
  const live = (r: Release) => skill.matrix.flatMap((m) => m.cells).filter((c) => c.binding?.release === r.id && c.state === "inSync")
  return (
    <>
      <ol>
        {all.map((r) => {
          const places = live(r)
          const deployable = isUsable(r) && !skill.row.plugin
          const tests = skill.attestations.filter((a) => a.release === r.id)
          const agents = [...new Set(tests.map((t) => t.agent))]
          const before = all.find((x) => x.id === r.parent) ?? all.find((x) => x.seq < r.seq)
          return (
            <li key={r.id} className="border-t py-5 first:border-t-0 first:pt-0">
              <div className="flex gap-4">
                <Mask digest={r.digest} size={54} className={r.status === "rejected" ? "opacity-45 grayscale" : undefined} />
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                    <h2 className="text-base font-semibold">{releaseName(r)}</h2>
                    {r.status !== "ready" && <State tone={STATUS[r.status].tone}>{STATUS[r.status].label}</State>}
                    <span className="text-[0.8125rem] text-muted-foreground">{when(r.createdAt)}</span>
                    <span className="font-mono text-xs text-muted-foreground" title="Mã nội dung">{short(r.digest)}</span>
                  </div>
                  {r.note && <p className="mt-1.5 max-w-[64ch] text-sm leading-relaxed whitespace-pre-line">{r.note}</p>}
                  <p className="mt-1 text-[0.8125rem] leading-relaxed break-words text-muted-foreground">{origin(r, all, about.data?.home)}</p>
                  <div className="mt-2 flex flex-wrap gap-x-5 gap-y-1">
                    {agents.map((a) => {
                      const pass = tests.find((t) => t.agent === a)?.verdict === "pass"
                      return <State key={a} tone={pass ? "ok" : "bad"}>{agentName(a)} {pass ? "đạt" : "không đạt"}</State>
                    })}
                    {places.length > 0 && <span className="text-[0.8125rem] text-muted-foreground">Đang dùng ở {places.length} nơi</span>}
                  </div>
                </div>
                <div className="flex shrink-0 items-start gap-1.5">
                  {deployable && (
                    <Button size="sm" variant="outline" className="hidden sm:inline-flex" onClick={() => deploy({ skill: r.skill, release: r.id })}>Triển khai</Button>
                  )}
                  <DropdownMenu>
                    <DropdownMenuTrigger render={<Button size="icon-sm" variant="ghost" aria-label={`Thao tác khác với ${releaseName(r)}`} />}>
                      <EllipsisIcon />
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="end" className="w-52">
                      {deployable && <DropdownMenuItem className="sm:hidden" onClick={() => deploy({ skill: r.skill, release: r.id })}>Triển khai</DropdownMenuItem>}
                      {before && <DropdownMenuItem onClick={() => setCompare([before, r])}>So với {releaseName(before)}</DropdownMenuItem>}
                      <DropdownMenuItem onClick={() => setEdit(r)}>Đổi tên, ghi chú</DropdownMenuItem>
                    </DropdownMenuContent>
                  </DropdownMenu>
                </div>
              </div>
              {isWaiting(r, all) && <CandidateReview release={r} skill={skill} />}
            </li>
          )
        })}
      </ol>
      <Dialog open={!!compare} onOpenChange={(o) => !o && setCompare(null)}>
        <DialogContent className="flex max-h-[88dvh] flex-col sm:max-w-3xl">
          <DialogHeader>
            <DialogTitle className="title text-lg">{compare && `${releaseName(compare[0])} → ${releaseName(compare[1])}`}</DialogTitle>
            <DialogDescription>Dòng bỏ có dấu −, dòng thêm có dấu +.</DialogDescription>
          </DialogHeader>
          <div className="scroll-quiet min-h-0 flex-1 overflow-y-auto">{compare && <DiffView from={{ release: compare[0].id }} to={{ release: compare[1].id }} />}</div>
        </DialogContent>
      </Dialog>
      {edit && <Edit key={edit.id} release={edit} close={() => setEdit(null)} />}
    </>
  )
}

function Edit({ release: r, close }: { release: Release; close: () => void }) {
  const [label, setLabel] = useState(r.label ?? "")
  const [note, setNote] = useState(r.note)
  const save = useAct("release.edit", close)
  const edit: ReleaseEdit = { label: label.trim(), note: note.trim() }
  return (
    <Dialog open onOpenChange={(o) => !o && close()}>
      <DialogContent>
        <form className="contents" onSubmit={(e) => { e.preventDefault(); save.mutate({ id: r.id, edit }) }}>
          <DialogHeader>
            <DialogTitle className="title text-lg">Đổi tên bản {releaseName(r)}</DialogTitle>
            <DialogDescription>Nội dung của bản không đổi, chỉ đổi cách gọi.</DialogDescription>
          </DialogHeader>
          <Field>
            <FieldLabel htmlFor="release-label">Tên</FieldLabel>
            <Input id="release-label" value={label} onChange={(e) => setLabel(e.target.value)} placeholder={`v${r.seq}`} />
            <FieldDescription>Để trống thì dùng số thứ tự.</FieldDescription>
          </Field>
          <Field>
            <FieldLabel htmlFor="release-note">Ghi chú</FieldLabel>
            <Textarea id="release-note" rows={4} value={note} onChange={(e) => setNote(e.target.value)} placeholder="Bản này khác gì, làm để làm gì" />
          </Field>
          <DialogFooter>
            <Button type="button" variant="ghost" onClick={close}>Đóng</Button>
            <Button type="submit" disabled={save.isPending}>Lưu</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
