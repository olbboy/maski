import { createContext, type ReactNode, useContext, useEffect, useMemo, useState } from "react"
import { toast } from "sonner"
import type { Change } from "@/bindings/Change"
import type { Deployment } from "@/bindings/Deployment"
import type { PlanItem } from "@/bindings/PlanItem"
import { Swap } from "@/components/deployment-line"
import { Mask } from "@/components/mask"
import { Problem, State } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Sheet, SheetContent, SheetDescription, SheetFooter, SheetHeader, SheetTitle } from "@/components/ui/sheet"
import { Textarea } from "@/components/ui/textarea"
import { agentName, noticeText } from "@/lib/copy"
import { tilde } from "@/lib/format"
import { useAct, useCore } from "@/lib/queries"
import { isUsable, releaseName } from "@/lib/releases"

/** Either fixed changes to confirm, or a skill whose version and places are still to be chosen. */
export type DeployRequest =
  | { title: string; changes: Change[]; onDone?: () => void }
  | { skill: string; release?: string; scope?: string; agents?: string[] }

const Context = createContext<(r: DeployRequest) => void>(() => {})
export const useDeploy = () => useContext(Context)

export function DeployProvider({ children }: { children: ReactNode }) {
  const [request, setRequest] = useState<DeployRequest | null>(null)
  const [open, setOpen] = useState(false)
  // A new key per opening resets every choice inside.
  const [turn, setTurn] = useState(0)
  const show = useMemo(
    () => (r: DeployRequest) => {
      setRequest(r)
      setTurn((t) => t + 1)
      setOpen(true)
    },
    [],
  )
  return (
    <Context value={show}>
      {children}
      <Sheet open={open} onOpenChange={setOpen}>
        <SheetContent className="data-[side=right]:w-full data-[side=right]:sm:max-w-[34rem]">
          {request && <Deploy key={turn} request={request} close={() => setOpen(false)} />}
        </SheetContent>
      </Sheet>
    </Context>
  )
}

function useUndoToast() {
  const undo = useAct("rollback", () => toast.success("Đã quay lui, thư mục trở về như trước"))
  return (d: Deployment) =>
    toast.success(d.items.length === 1 ? "Đã triển khai vào 1 nơi" : `Đã triển khai vào ${d.items.length} nơi`, {
      description: "Mở phiên ADE mới để nạp bản này.",
      duration: 12_000,
      action: { label: "Quay lui", onClick: () => undo.mutate({ id: d.id }) },
    })
}

function Deploy({ request, close }: { request: DeployRequest; close: () => void }) {
  const fixed = "changes" in request
  const [release, setRelease] = useState(fixed ? "" : (request.release ?? ""))
  const [scope, setScope] = useState(fixed ? "" : (request.scope ?? "global"))
  const [agents, setAgents] = useState<string[]>(fixed ? [] : (request.agents ?? []))
  const [reason, setReason] = useState("")
  const skill = useCore("skill", fixed ? {} : { name: request.skill }, { enabled: !fixed })
  const ready = (skill.data?.releases ?? []).filter(isUsable)

  useEffect(() => {
    if (!fixed && !release && ready[0]) setRelease((ready.find((r) => r.status === "ready") ?? ready[0]).id)
  }, [fixed, release, ready])

  const changes: Change[] = fixed
    ? request.changes
    : release
      ? agents.map((agent) => ({ skill: request.skill, agent, scope, release }))
      : []
  const plan = useCore("plan", { changes }, { enabled: changes.length > 0 })
  const announce = useUndoToast()
  const deploy = useAct("deploy", (d) => {
    close()
    if (fixed) request.onDone?.()
    announce(d)
  })
  const items = changes.length > 0 ? (plan.data?.items ?? []) : []
  const work = items.filter((i) => !i.unchanged)
  const removing = work.length > 0 && work.every((i) => !i.change.release)
  const current = plan.data && !plan.isPlaceholderData
  const can = current && work.length > 0 && !plan.data.blocked && (!plan.data.needsReason || reason.trim().length > 0)
  const row = skill.data?.matrix.find((r) => r.scope === scope)

  return (
    <>
      <SheetHeader className="border-b px-5 py-4">
        <SheetTitle className="title pr-8 text-lg">{fixed ? request.title : `Triển khai ${request.skill}`}</SheetTitle>
        <SheetDescription>Xem trước từng thư mục. Chưa có gì được ghi cho tới khi bạn bấm nút ở dưới.</SheetDescription>
      </SheetHeader>
      <div className="scroll-quiet flex min-h-0 flex-1 flex-col gap-7 overflow-y-auto px-5 pb-6">
        {!fixed && (
          <>
            <div className="grid gap-4 sm:grid-cols-2">
              <Field>
                <FieldLabel htmlFor="deploy-release">Bản</FieldLabel>
                <Select value={release} onValueChange={(v) => setRelease(v as string)} items={ready.map((r) => ({ value: r.id, label: releaseName(r) }))}>
                  <SelectTrigger id="deploy-release" className="w-full">
                    <SelectValue placeholder={ready.length ? "Chọn bản" : "Chưa có bản dùng được"} />
                  </SelectTrigger>
                  <SelectContent>
                    {ready.map((r) => (
                      <SelectItem key={r.id} value={r.id}>
                        <Mask digest={r.digest} size={20} /> {releaseName(r)}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </Field>
              <Field>
                <FieldLabel htmlFor="deploy-scope">Phạm vi</FieldLabel>
                <Select value={scope} onValueChange={(v) => setScope(v as string)} items={(skill.data?.matrix ?? []).map((r) => ({ value: r.scope, label: r.path ? r.name : "Toàn máy" }))}>
                  <SelectTrigger id="deploy-scope" className="w-full">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {skill.data?.matrix.map((r) => (
                      <SelectItem key={r.scope} value={r.scope}>
                        {r.path ? r.name : "Toàn máy"}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </Field>
            </div>
            <fieldset>
              <legend className="mb-2 text-sm font-medium">ADE</legend>
              <div className="grid grid-cols-1 sm:grid-cols-2 sm:gap-x-6">
                {row?.cells.map((c) => (
                  <label key={c.agent} className="flex min-h-11 cursor-pointer items-center gap-3 border-t text-sm">
                    <Checkbox checked={agents.includes(c.agent)} onCheckedChange={(on) => setAgents((a) => (on ? [...a, c.agent] : a.filter((x) => x !== c.agent)))} />
                    <span className="flex-1">{agentName(c.agent)}</span>
                    {c.effective.digest && <Mask digest={c.effective.digest} size={22} />}
                  </label>
                ))}
              </div>
            </fieldset>
          </>
        )}
        {plan.error && <Problem error={plan.error} />}
        {changes.length === 0 && !fixed && <p className="text-sm text-muted-foreground">Chọn ít nhất một ADE để xem trước.</p>}
        {items.length > 0 && (
          <section aria-label="Xem trước" className="flex flex-col">
            <h3 className="mb-2 text-sm font-medium">Sẽ thay đổi</h3>
            {items.map((i) => (
              <Item key={i.path + i.change.agent} item={i} />
            ))}
          </section>
        )}
        {current && plan.data.needsReason && !plan.data.blocked && work.length > 0 && (
          <Field>
            <FieldLabel htmlFor="deploy-reason">Vì sao vẫn triển khai?</FieldLabel>
            <Textarea id="deploy-reason" rows={3} value={reason} onChange={(e) => setReason(e.target.value)} placeholder="Ví dụ: đã chạy thử tay trên dự án phụ" />
            <FieldDescription>Có cảnh báo ở trên nên cần ghi lý do. Nó được lưu trong Lịch sử.</FieldDescription>
          </Field>
        )}
      </div>
      <SheetFooter className="border-t px-5 py-4 pb-[max(1rem,env(safe-area-inset-bottom))]">
        <Button size="lg" className="w-full" disabled={!can || deploy.isPending} onClick={() => plan.data && deploy.mutate({ changes, token: plan.data.token, reason: reason.trim() || null })}>
          {deploy.isPending
            ? "Đang ghi"
            : items.length > 0 && work.length === 0
              ? "Mọi nơi đã đúng bản này"
              : `${removing ? "Gỡ khỏi" : "Triển khai lên"} ${work.length || ""} nơi`.replace("  ", " ")}
        </Button>
      </SheetFooter>
    </>
  )
}

function Item({ item: i }: { item: PlanItem }) {
  const about = useCore("about")
  return (
    <div className="border-t py-3">
      <div className="flex items-center gap-3">
        <Swap before={i.before.digest} after={i.after.digest} size={34} />
        <div className="min-w-0 flex-1">
          <p className="truncate text-sm font-medium">
            {i.change.skill} <span className="font-normal text-muted-foreground">trên</span> {agentName(i.change.agent)}
          </p>
          <p className="truncate font-mono text-xs text-muted-foreground" title={i.path}>{tilde(i.path, about.data?.home)}</p>
        </div>
        <span className="shrink-0 text-xs tabular-nums text-muted-foreground">
          {i.unchanged ? "không đổi" : `${[i.added && `+${i.added}`, i.modified && `~${i.modified}`, i.removed && `−${i.removed}`].filter(Boolean).join(" ")} file`}
        </span>
      </div>
      {(i.notices.length > 0 || i.alsoReaches.length > 0) && !i.unchanged && (
        <ul className="mt-2.5 flex flex-col gap-1.5">
          {i.notices.map((n) => (
            <li key={n.code}>
              <State tone={n.severity === "block" ? "bad" : n.severity === "confirm" ? "warn" : "quiet"} className="items-start font-normal leading-relaxed [&_svg]:mt-1">
                <span className="min-w-0 break-words">{noticeText(n)}</span>
              </State>
            </li>
          ))}
          {i.alsoReaches.length > 0 && (
            <li>
              <State tone="quiet" className="items-start font-normal leading-relaxed [&_svg]:mt-1">Thư mục này cũng được {i.alsoReaches.map(agentName).join(", ")} đọc.</State>
            </li>
          )}
        </ul>
      )}
    </div>
  )
}
