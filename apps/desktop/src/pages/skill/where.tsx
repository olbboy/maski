import { FolderOpenIcon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"
import type { Cell } from "@/bindings/Cell"
import type { DriftAction } from "@/bindings/DriftAction"
import type { SkillDetail } from "@/bindings/SkillDetail"
import { useDeploy } from "@/components/deploy-sheet"
import { DiffView } from "@/components/diff-view"
import { Mask, TurningMask } from "@/components/mask"
import { Section, State } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Field, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { agentName, CELL } from "@/lib/copy"
import { tilde } from "@/lib/format"
import { openFolder, openLabel } from "@/lib/open-folder"
import { useAct, useCore } from "@/lib/queries"
import { releaseName } from "@/lib/releases"

export function Where({ skill }: { skill: SkillDetail }) {
  const rows = skill.matrix.filter((r) => !r.path || r.cells.some((c) => c.ownDigest || c.binding))
  const others = skill.matrix.length - rows.length
  return (
    <div className="flex flex-col gap-10">
      {rows.map((r) => (
        <Section key={r.scope} title={r.path ? r.name : "Toàn máy"} note={r.path ? r.path : "Áp dụng ở mọi dự án, trừ khi dự án có bản riêng."}>
          <ul>
            {r.cells.map((c) => <Place key={c.agent} cell={c} skill={skill} />)}
          </ul>
        </Section>
      ))}
      {others > 0 && <p className="text-sm text-muted-foreground">{others} dự án khác không có bản riêng của skill này.</p>}
    </div>
  )
}

function explain(c: Cell): string {
  const e = c.effective
  switch (e.state) {
    case "absent":
      return "ADE này không thấy skill."
    case "several":
      return `Thấy ${e.hidden.length + 1} bản cùng lúc: ${[e.folder, ...e.hidden.map(parent)].join(", ")}.`
    case "unclear":
      return `Có ở ${[e.folder, ...e.hidden.map(parent)].join(" và ")}. Tài liệu không nói bản nào được chọn.`
    default:
      return e.hidden.length ? `Đọc từ ${e.folder}, che ${e.hidden.length} bản khác.` : `Đọc từ ${e.folder}.`
  }
}
const parent = (p: string) => p.split(/[/\\]/).slice(0, -1).join("/")

function Place({ cell: c, skill }: { cell: Cell; skill: SkillDetail }) {
  const deploy = useDeploy()
  const about = useCore("about")
  const hold = useAct("hold")
  const [open, setOpen] = useState(false)
  const info = CELL[c.state]
  const name = skill.row.name
  const digest = c.effective.digest ?? c.binding?.digest
  const known = skill.releases.find((r) => r.digest === digest)
  const usable = !!skill.row.latest && !skill.row.plugin
  const edited = c.state === "drifted" || c.state === "ignored"
  const again = (release: string) => deploy({ title: `Đặt lại ${name}`, changes: [{ skill: name, agent: c.agent, scope: c.scope, release }] })
  return (
    <li className="flex flex-wrap items-center gap-x-4 gap-y-2 border-t py-3">
      <span className="grid w-9 shrink-0 place-items-center">
        {digest ? <TurningMask digest={digest} bare={!known} size={38} /> : <span className="h-9 w-7 rounded-[45%] border border-dashed border-input" />}
      </span>
      <span className="min-w-0 flex-1 basis-48">
        <span className="flex flex-wrap items-baseline gap-x-2.5">
          <span className="text-sm font-semibold">{agentName(c.agent)}</span>
          {known && <span className="text-[0.8125rem] text-muted-foreground">{releaseName(known)}</span>}
          {c.verdict === "pass" && <span className="text-[0.8125rem] text-ok">đã thử đạt</span>}
          {c.verdict === "fail" && <span className="text-[0.8125rem] text-bad">thử không đạt</span>}
        </span>
        <span className="mt-0.5 block text-[0.8125rem] leading-relaxed break-words text-muted-foreground">{tilde(explain(c), about.data?.home)}</span>
      </span>
      <State tone={info.tone} className="max-sm:ml-13">{info.label}</State>
      <span className="flex gap-1.5">
        {edited && <Button size="sm" variant={c.state === "ignored" ? "outline" : "default"} onClick={() => setOpen(true)}>Xem chỗ sửa</Button>}
        {c.state === "missing" && c.binding && <Button size="sm" onClick={() => again(c.binding?.release as string)}>Đặt lại</Button>}
        {c.newer && !c.binding?.held && c.state === "inSync" && <Button size="sm" variant="outline" onClick={() => deploy({ skill: name, release: c.newer?.id, scope: c.scope, agents: [c.agent] })}>Lên {c.newer.name}</Button>}
        {c.binding?.held && <Button size="sm" variant="outline" onClick={() => hold.mutate({ skill: name, agent: c.agent, scope: c.scope, held: false })}>Nhận bản mới lại</Button>}
        {(c.state === "empty" || c.state === "inherited") && usable && <Button size="sm" variant="outline" onClick={() => deploy({ skill: name, scope: c.scope, agents: [c.agent] })}>Đặt vào đây</Button>}
        {c.effective.path && (
          <Button size="icon-sm" variant="ghost" aria-label={openLabel(`Mở thư mục cho ${agentName(c.agent)}`, `Chép đường dẫn cho ${agentName(c.agent)}`)} onClick={() => openFolder(c.effective.path as string)}>
            <FolderOpenIcon />
          </Button>
        )}
      </span>
      {edited && <Drift cell={c} skill={skill} open={open} onOpenChange={setOpen} />}
    </li>
  )
}

function Drift({ cell: c, skill, open, onOpenChange }: { cell: Cell; skill: SkillDetail; open: boolean; onOpenChange: (o: boolean) => void }) {
  const [note, setNote] = useState("")
  const deploy = useDeploy()
  const resolve = useAct("drift.resolve", () => {
    onOpenChange(false)
    toast.success("Đã xử lý chỗ sửa tay")
  })
  const act = (action: DriftAction) => resolve.mutate({ skill: skill.row.name, agent: c.agent, scope: c.scope, action, note })
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="flex max-h-[88dvh] flex-col sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle className="title text-lg">{skill.row.name} bị sửa trên {agentName(c.agent)}</DialogTitle>
          <DialogDescription>Bên trái là bản đã triển khai, bên phải là nội dung đang nằm trong thư mục.</DialogDescription>
        </DialogHeader>
        <div className="flex items-center gap-3 text-sm">
          <Mask digest={c.binding?.digest} size={40} /> {c.bound?.name} <span aria-hidden>→</span> <Mask digest={c.ownDigest} size={40} bare /> trên đĩa
        </div>
        <div className="scroll-quiet -mx-1 min-h-0 flex-1 overflow-y-auto px-1">
          {open && <DiffView from={{ release: c.binding?.release }} to={{ path: c.path }} />}
        </div>
        <Field>
          <FieldLabel htmlFor="drift-note">Ghi chú cho bản mới (không bắt buộc)</FieldLabel>
          <Input id="drift-note" value={note} onChange={(e) => setNote(e.target.value)} placeholder="Đã sửa gì, vì sao" />
        </Field>
        <DialogFooter>
          {c.state !== "ignored" && <Button variant="ghost" onClick={() => act("ignore")} disabled={resolve.isPending}>Bỏ qua lần này</Button>}
          <Button
            variant="outline"
            onClick={() => {
              onOpenChange(false)
              deploy({ title: `Trả ${skill.row.name} về bản đã triển khai`, changes: [{ skill: skill.row.name, agent: c.agent, scope: c.scope, release: c.binding?.release ?? null }] })
            }}
          >
            Trả về bản cũ
          </Button>
          <Button onClick={() => act("adopt")} disabled={resolve.isPending}>Giữ thành bản mới</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
