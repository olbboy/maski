import { FileUpIcon, FolderOpenIcon, PlayIcon, SquareIcon, Trash2Icon } from "lucide-react"
import { useRef, useState } from "react"
import { toast } from "sonner"
import type { Arm } from "@/bindings/Arm"
import type { Attestation } from "@/bindings/Attestation"
import type { ParsedEvidence } from "@/bindings/ParsedEvidence"
import type { SkillDetail } from "@/bindings/SkillDetail"
import type { Trial } from "@/bindings/Trial"
import type { Verdict } from "@/bindings/Verdict"
import { Mask } from "@/components/mask"
import { Nothing, Section, State } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Textarea } from "@/components/ui/textarea"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { ARM, agentName, CAVEAT, codeText, FORMAT } from "@/lib/copy"
import { num, percent, when } from "@/lib/format"
import { openFolder } from "@/lib/open-folder"
import { useAct, useAgents, useCore } from "@/lib/queries"
import { isUsable, releaseName } from "@/lib/releases"
import { cn } from "@/lib/utils"

type Preset = { release: string; agent?: string; model?: string; version?: string; verdict?: Verdict }

export function Trials({ skill }: { skill: SkillDetail }) {
  const [record, setRecord] = useState<Preset | null>(null)
  const trials = useCore("trials", { skill: skill.row.name })
  const latest = skill.row.latest
  if (skill.row.releases === 0) return <Nothing title="Cần có bản trong kho trước">Ghi nhận skill, rồi thử từng bản với cùng một yêu cầu để so kết quả.</Nothing>
  return (
    <div className="flex flex-col gap-12">
      <Section
        title="Kết quả đã ghi"
        note="Lần ghi mới nhất của mỗi ADE quyết định bản đó có được triển khai mà không cần lý do hay không."
        action={latest && <Button variant="outline" size="sm" onClick={() => setRecord({ release: latest.id })}>Ghi kết quả</Button>}
      >
        <Records skill={skill} />
      </Section>
      <Section title="Thử đối chiếu" note="Chạy cùng một yêu cầu trên nhiều bản, mỗi bản trong một thư mục tạm riêng. Maski không tự chấm; bạn đọc rồi quyết.">
        <NewTrial skill={skill} />
      </Section>
      {(trials.data?.length ?? 0) > 0 && (
        <Section title="Các lượt thử">
          <div className="flex flex-col gap-8">
            {trials.data?.map((t) => <TrialCard key={t.id} trial={t} onRecord={setRecord} />)}
          </div>
        </Section>
      )}
      {record && <Record key={`${record.release}${record.agent}`} preset={record} skill={skill} close={() => setRecord(null)} />}
    </div>
  )
}

function Records({ skill }: { skill: SkillDetail }) {
  const remove = useAct("attest.delete")
  if (skill.attestations.length === 0) return <Nothing title="Chưa có kết quả nào">Chạy thử đối chiếu ở dưới, hoặc tự dùng skill rồi ghi lại đạt hay không.</Nothing>
  return (
    <ul>
      {skill.attestations.map((a) => {
        const r = skill.releases.find((x) => x.id === a.release)
        return (
          <li key={a.id} className="flex items-start gap-4 border-t py-3">
            <Mask digest={r?.digest} size={34} />
            <div className="min-w-0 flex-1">
              <p className="flex flex-wrap items-center gap-x-3 text-sm">
                <span className="font-semibold">{r && releaseName(r)} trên {agentName(a.agent)}</span>
                <State tone={a.verdict === "pass" ? "ok" : "bad"}>{a.verdict === "pass" ? "Đạt" : "Không đạt"}</State>
                <span className="text-[0.8125rem] text-muted-foreground">{when(a.createdAt)}</span>
              </p>
              <p className="mt-0.5 text-[0.8125rem] text-muted-foreground">{[a.agentVersion && `bản ${a.agentVersion}`, a.model, a.effort && `mức ${a.effort}`].filter(Boolean).join(", ") || "Không ghi model"}</p>
              {a.note && <p className="mt-1 text-sm leading-relaxed">{a.note}</p>}
              {a.evidence && <Numbers evidence={a.evidence} />}
            </div>
            <Button size="icon-sm" variant="ghost" aria-label="Xoá kết quả này" onClick={() => remove.mutate({ id: a.id })}><Trash2Icon /></Button>
          </li>
        )
      })}
    </ul>
  )
}

function Numbers({ evidence: e }: { evidence: NonNullable<Attestation["evidence"]> }) {
  const bar = (label: string, v: number | null, strong: boolean) =>
    v !== null && (
      <div className="grid grid-cols-[6.5rem_minmax(0,1fr)_3rem] items-center gap-3 text-[0.8125rem]">
        <span className="text-muted-foreground">{label}</span>
        <span className="h-2 overflow-hidden rounded-full bg-muted"><span className={cn("block h-full rounded-full", strong ? "bg-foreground" : "bg-muted-foreground/60")} style={{ width: `${v * 100}%` }} /></span>
        <span className="text-right font-medium tabular-nums">{percent(v)}</span>
      </div>
    )
  return (
    <div className="mt-2.5 flex max-w-md flex-col gap-1.5">
      {bar("Có skill", e.passRate, true)}
      {bar("Không skill", e.passRateWithout, false)}
      <p className="text-[0.8125rem] leading-relaxed text-muted-foreground">
        {FORMAT[e.format] ?? e.format}, {num(e.cases)} tình huống, {num(e.runs)} lượt{e.costUsd !== null && `, ${e.costUsd.toFixed(2)} USD`}
        {e.caveats.length > 0 && `. Lưu ý: ${e.caveats.map((c) => (CAVEAT[c] ?? c).toLowerCase()).join("; ")}`}.
      </p>
      {e.failed.length > 0 && <p className="text-[0.8125rem] leading-relaxed text-bad">Không đạt: {e.failed.slice(0, 5).join(", ")}{e.failed.length > 5 && ` và ${e.failed.length - 5} tình huống nữa`}</p>}
    </div>
  )
}

function Record({ preset, skill, close }: { preset: Preset; skill: SkillDetail; close: () => void }) {
  const choices = useAgents() ?? []
  const [release, setRelease] = useState(preset.release)
  const [agent, setAgent] = useState(preset.agent ?? "")
  const [verdict, setVerdict] = useState<Verdict | "">(preset.verdict ?? "")
  const [model, setModel] = useState(preset.model ?? "")
  const [effort, setEffort] = useState("")
  const [note, setNote] = useState("")
  const [parsed, setParsed] = useState<ParsedEvidence | null>(null)
  const file = useRef<HTMLInputElement>(null)
  const read = useAct("evidence.read", (p) => {
    setParsed(p)
    setVerdict((v) => v || p.suggested)
    if (p.evidence.model) setModel((m) => m || (p.evidence.model as string))
  })
  const save = useAct("attest", () => {
    toast.success("Đã ghi kết quả")
    close()
  })
  const releases = skill.releases.filter(isUsable)
  const submit = () => save.mutate({ release, agent, verdict, note, model: model.trim() || null, effort: effort.trim() || null, agentVersion: preset.version ?? null, evidence: parsed?.evidence ?? null })
  return (
    <Dialog open onOpenChange={(o) => !o && close()}>
      <DialogContent className="scroll-quiet max-h-[90dvh] overflow-y-auto sm:max-w-lg">
        <form className="contents" onSubmit={(e) => { e.preventDefault(); submit() }}>
          <DialogHeader>
            <DialogTitle className="title text-lg">Ghi kết quả thử</DialogTitle>
            <DialogDescription>Đạt trên ADE này không có nghĩa là đạt trên ADE khác.</DialogDescription>
          </DialogHeader>
          <div className="grid gap-4 sm:grid-cols-2">
            <Field>
              <FieldLabel htmlFor="rec-release">Bản</FieldLabel>
              <Select value={release} onValueChange={(v) => setRelease(v as string)} items={releases.map((r) => ({ value: r.id, label: releaseName(r) }))}>
                <SelectTrigger id="rec-release" className="w-full"><SelectValue /></SelectTrigger>
                <SelectContent>{releases.map((r) => <SelectItem key={r.id} value={r.id}><Mask digest={r.digest} size={20} /> {releaseName(r)}</SelectItem>)}</SelectContent>
              </Select>
            </Field>
            <Field>
              <FieldLabel htmlFor="rec-agent">ADE</FieldLabel>
              <Select value={agent || null} onValueChange={(v) => setAgent(v as string)} items={choices.map((a) => ({ value: a.id, label: agentName(a.id) }))}>
                <SelectTrigger id="rec-agent" className="w-full"><SelectValue placeholder="Chọn ADE đã thử" /></SelectTrigger>
                <SelectContent>{choices.map((a) => <SelectItem key={a.id} value={a.id}>{agentName(a.id)}</SelectItem>)}</SelectContent>
              </Select>
            </Field>
            <Field>
              <FieldLabel htmlFor="rec-model">Model</FieldLabel>
              <Input id="rec-model" value={model} onChange={(e) => setModel(e.target.value)} placeholder="Ví dụ: opus" />
            </Field>
            <Field>
              <FieldLabel htmlFor="rec-effort">Mức suy nghĩ</FieldLabel>
              <Input id="rec-effort" value={effort} onChange={(e) => setEffort(e.target.value)} placeholder="Ví dụ: high" />
            </Field>
          </div>
          <Field>
            <FieldLabel>Kết quả</FieldLabel>
            <ToggleGroup variant="outline" aria-label="Kết quả" value={verdict ? [verdict] : []} onValueChange={(v) => setVerdict((v[0] as Verdict) ?? "")} className="w-full">
              <ToggleGroupItem value="pass" className="flex-1">Đạt</ToggleGroupItem>
              <ToggleGroupItem value="fail" className="flex-1">Không đạt</ToggleGroupItem>
            </ToggleGroup>
          </Field>
          <Field>
            <FieldLabel htmlFor="rec-note">Đã thử gì</FieldLabel>
            <Textarea id="rec-note" rows={3} value={note} onChange={(e) => setNote(e.target.value)} placeholder="Ví dụ: dựng một trang từ brief thật, bố cục đúng, còn sai cỡ chữ" />
          </Field>
          <div>
            <input ref={file} type="file" accept=".json,.xml" className="sr-only" tabIndex={-1} aria-hidden onChange={async (e) => {
              const f = e.target.files?.[0]
              e.target.value = ""
              if (f) read.mutate({ fileName: f.name, text: await f.text() })
            }} />
            <Button type="button" variant="outline" size="sm" disabled={read.isPending} onClick={() => file.current?.click()}><FileUpIcon aria-hidden /> {parsed ? "Chọn file khác" : "Đính kèm file kết quả"}</Button>
            {parsed ? <><p className="mt-3 text-sm font-medium break-all">{parsed.evidence.fileName}</p><Numbers evidence={parsed.evidence} /></> : <FieldDescription className="mt-2">Nhận file của claude plugin eval, skill-creator, promptfoo hoặc JUnit XML.</FieldDescription>}
          </div>
          <DialogFooter>
            <Button type="button" variant="ghost" onClick={close}>Đóng</Button>
            <Button type="submit" disabled={!agent || !verdict || save.isPending}>Lưu kết quả</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

const BARE = "none"
function NewTrial({ skill }: { skill: SkillDetail }) {
  const agents = useAgents()
  const usable = agents?.filter((a) => a.cliFound) ?? []
  const releases = skill.releases.filter(isUsable)
  const [picked, setPicked] = useState<string[]>(() => [...releases.slice(0, 2).map((r) => r.id), ...(releases.length < 2 ? [BARE] : [])])
  const [agent, setAgent] = useState("")
  const [prompt, setPrompt] = useState("")
  const [model, setModel] = useState("")
  const chosen = agent || usable[0]?.id || ""
  const run = useAct("trial.run")
  const prepare = useAct("trial.create", () => toast.success("Đã chuẩn bị thư mục thử"))
  const start = useAct("trial.create", (t) => run.mutate({ id: t.id }))
  const params = { skill: skill.row.name, agent: chosen, arms: picked.map((p) => (p === BARE ? null : p)), prompt, model: model.trim() || null }
  const busy = start.isPending || prepare.isPending
  const ok = picked.length > 0 && picked.length <= 4 && !!chosen
  if (agents && usable.length === 0) return <Nothing title="Không thấy lệnh của ADE nào trên máy">Maski cần lệnh như claude hoặc codex để chạy thử. Bạn vẫn có thể tự thử rồi ghi kết quả.</Nothing>
  const box = (id: string, label: string, digest?: string) => (
    <label key={id} className="flex min-h-11 cursor-pointer items-center gap-3 rounded-lg border bg-card px-3 text-sm has-data-checked:border-foreground">
      <Checkbox checked={picked.includes(id)} onCheckedChange={(on) => setPicked((p) => (on ? [...p, id] : p.filter((x) => x !== id)))} />
      {digest && <Mask digest={digest} size={26} />}
      {label}
    </label>
  )
  return (
    <div className="flex flex-col gap-5">
      <fieldset>
        <legend className="mb-2 text-sm font-medium">So những bản nào</legend>
        <div className="flex flex-wrap gap-2">
          {releases.slice(0, 8).map((r) => box(r.id, releaseName(r), r.digest))}
          {box(BARE, "Không dùng skill")}
        </div>
        {picked.length > 4 && <p className="mt-2 text-[0.8125rem] text-warn">Mỗi lượt so tối đa 4 bản.</p>}
      </fieldset>
      <Field>
        <FieldLabel htmlFor="trial-prompt">Yêu cầu</FieldLabel>
        <Textarea id="trial-prompt" rows={4} value={prompt} onChange={(e) => setPrompt(e.target.value)} placeholder="Viết đúng như khi bạn nhờ ADE làm việc thật" />
      </Field>
      <div className="grid gap-4 sm:grid-cols-2">
        <Field>
          <FieldLabel htmlFor="trial-agent">Chạy bằng</FieldLabel>
          <Select value={chosen || null} onValueChange={(v) => setAgent(v as string)} items={usable.map((a) => ({ value: a.id, label: agentName(a.id) }))}>
            <SelectTrigger id="trial-agent" className="w-full"><SelectValue /></SelectTrigger>
            <SelectContent>{usable.map((a) => <SelectItem key={a.id} value={a.id}>{agentName(a.id)}</SelectItem>)}</SelectContent>
          </Select>
        </Field>
        <Field>
          <FieldLabel htmlFor="trial-model">Model</FieldLabel>
          <Input id="trial-model" value={model} onChange={(e) => setModel(e.target.value)} placeholder="Để trống: mặc định của ADE" />
        </Field>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <Button disabled={!ok || !prompt.trim() || busy} onClick={() => start.mutate(params)}><PlayIcon aria-hidden /> Chạy {picked.length || ""} bản</Button>
        <Button variant="outline" disabled={!ok || busy} onClick={() => prepare.mutate(params)}>Chỉ chuẩn bị thư mục</Button>
      </div>
      <p className="text-[0.8125rem] leading-relaxed text-muted-foreground">Mỗi bản là một lần gọi {agentName(chosen)} thật, tính vào hạn mức của bạn. Agent chạy với đúng quyền đang có, Maski không nới thêm.</p>
    </div>
  )
}

function TrialCard({ trial: first, onRecord }: { trial: Trial; onRecord: (p: Preset) => void }) {
  const running = first.arms.some((a) => a.state === "running")
  const live = useCore("trial", { id: first.id }, {
    enabled: running,
    refetchInterval: (q) => ((q.state.data ?? first).arms.some((a) => a.state === "running") ? 1200 : false),
  })
  const t = (running && live.data) || first
  const cancel = useAct("trial.cancel")
  const run = useAct("trial.run")
  const remove = useAct("trial.delete")
  const still = t.arms.some((a) => a.state === "running")
  return (
    <article className="rounded-lg border bg-card">
      <header className="flex flex-wrap items-start gap-x-4 gap-y-2 px-4 pt-4 pb-3">
        <div className="min-w-0 flex-1 basis-60">
          <p className="line-clamp-3 text-sm leading-relaxed font-medium">{t.prompt || "Chưa có yêu cầu, chạy bằng tay"}</p>
          <p className="mt-1 text-[0.8125rem] text-muted-foreground">{agentName(t.agent)} {t.agentVersion}{t.model && `, ${t.model}`}, {when(t.createdAt)}{t.alias !== t.skill && `. Tên trong lượt thử: ${t.alias}`}</p>
        </div>
        <div className="flex gap-1.5">
          {still ? (
            <Button size="sm" variant="outline" onClick={() => cancel.mutate({ id: t.id })}><SquareIcon aria-hidden /> Dừng</Button>
          ) : (
            <>
              {t.prompt && <Button size="sm" variant="outline" disabled={run.isPending} onClick={() => run.mutate({ id: t.id })}>{t.arms[0]?.state === "ready" ? "Chạy" : "Chạy lại"}</Button>}
              <Button size="icon-sm" variant="ghost" aria-label="Xoá lượt thử" onClick={() => remove.mutate({ id: t.id })}><Trash2Icon /></Button>
            </>
          )}
        </div>
      </header>
      <div className="grid border-t md:auto-cols-fr md:grid-flow-col">
        {t.arms.map((a) => <ArmView key={a.folder} arm={a} trial={t} onRecord={onRecord} />)}
      </div>
    </article>
  )
}

function ArmView({ arm: a, trial: t, onRecord }: { arm: Arm; trial: Trial; onRecord: (p: Preset) => void }) {
  const known = a.error && /^(process|trial|io)\./.test(a.error)
  const record = (verdict: Verdict) => onRecord({ release: a.release as string, agent: t.agent, model: t.model ?? undefined, version: t.agentVersion ?? undefined, verdict })
  return (
    <section aria-label={a.name || "Không dùng skill"} className="flex min-w-0 flex-col gap-3 border-t p-4 first:border-t-0 md:border-t-0 md:border-l md:first:border-l-0">
      <div className="flex items-center gap-2.5">
        {a.digest ? <Mask digest={a.digest} size={30} /> : <span className="h-7.5 w-6 rounded-[45%] border border-dashed border-input" />}
        <span className="min-w-0 flex-1 truncate text-sm font-semibold">{a.name || "Không skill"}</span>
        <State tone={ARM[a.state].tone}>{ARM[a.state].label}</State>
      </div>
      {a.error && <p className="text-[0.8125rem] break-words text-bad">{known ? codeText(a.error) : a.error}</p>}
      {a.output && <pre tabIndex={0} className="scroll-quiet max-h-96 overflow-y-auto font-sans text-sm leading-relaxed break-words whitespace-pre-wrap">{a.output}</pre>}
      {a.created.length > 0 && <p className="text-[0.8125rem] break-words text-muted-foreground">File tạo ra: {a.created.slice(0, 8).join(", ")}{a.created.length > 8 && ` và ${a.created.length - 8} file nữa`}</p>}
      <div className="mt-auto flex flex-wrap items-center gap-1.5 pt-1">
        {a.release && a.state === "done" && (
          <>
            <Button size="sm" variant="outline" onClick={() => record("pass")}>Đạt</Button>
            <Button size="sm" variant="outline" onClick={() => record("fail")}>Không đạt</Button>
          </>
        )}
        <Button size="sm" variant="ghost" onClick={() => openFolder(a.folder)}><FolderOpenIcon aria-hidden /> Thư mục</Button>
        {a.seconds !== null && <span className="ml-auto text-xs tabular-nums text-muted-foreground">{num(a.seconds)} giây</span>}
      </div>
    </section>
  )
}
