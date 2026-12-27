import { useVirtualizer } from "@tanstack/react-virtual"
import { SearchIcon } from "lucide-react"
import { useMemo, useRef, useState } from "react"
import type { BoardCell } from "@/bindings/BoardCell"
import type { BoardRow } from "@/bindings/BoardRow"
import { useDeploy } from "@/components/deploy-sheet"
import { TurningMask } from "@/components/mask"
import { Problem, TONE } from "@/components/page"
import { Button } from "@/components/ui/button"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { agentName, CELL } from "@/lib/copy"
import { num, plain } from "@/lib/format"
import { useCore } from "@/lib/queries"
import { go, href } from "@/lib/router"
import { cn } from "@/lib/utils"

type Show = "kept" | "issues" | "all"
const SHOW = [
  { value: "kept", label: "Đã ghi nhận" },
  { value: "issues", label: "Cần để ý" },
  { value: "all", label: "Mọi skill" },
]
const issue = (c: BoardCell) => ["drifted", "missing", "broken"].includes(c.state) || c.load === "several" || c.load === "unclear" || c.newer

export default function BoardPage({ scope = "global" }: { scope?: string }) {
  const board = useCore("board", { scope })
  const projects = useCore("projects")
  const [show, setShow] = useState<Show | null>(null)
  const [text, setText] = useState("")
  // Belongs to one place, so a choice made for the whole machine never carries over to a project.
  const [choice, setChoice] = useState<{ scope: string; skills: string[] }>({ scope, skills: [] })
  const picked = choice.scope === scope ? choice.skills : []
  const setPicked = (f: (p: string[]) => string[]) => setChoice({ scope, skills: f(picked) })
  const deploy = useDeploy()
  const all = board.data?.rows ?? []
  const mode: Show = show ?? (all.some((r) => r.latest) ? "kept" : "all")
  const rows = useMemo(() => {
    const q = plain(text.trim())
    return all.filter((r) => (mode === "all" || (mode === "kept" ? r.latest : r.cells.some(issue))) && (!q || plain(r.skill).includes(q)))
  }, [all, mode, text])
  const scopes = [{ value: "global", label: "Toàn máy" }, ...(projects.data ?? []).map((p) => ({ value: p.id, label: p.name }))]
  // Bring every picked skill to its latest version, only where it is already deployed.
  const updates = all.filter((r) => picked.includes(r.skill)).flatMap((r) =>
    r.cells.filter((c) => (c.newer || c.state === "missing") && r.latest).map((c) => ({ skill: r.skill, agent: c.agent, scope, release: r.latest?.id ?? null })),
  )
  const outdated = rows.filter((r) => r.cells.some((c) => c.newer))
  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex flex-col gap-4 px-4 pt-6 pb-4 sm:px-8 lg:px-10 lg:pt-10">
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div>
            <h1 className="title text-[1.75rem] sm:text-[2.125rem]">Ma trận</h1>
            <p className="mt-2 max-w-[60ch] text-[0.9375rem] leading-relaxed text-muted-foreground">Mỗi ô là bản mà ADE thật sự nạp. Cùng một mặt nạ là cùng một nội dung.</p>
          </div>
          {picked.length > 0 ? (
            <div className="flex flex-wrap gap-2">
              <Button size="lg" variant="ghost" onClick={() => setPicked(() => [])}>Bỏ chọn</Button>
              <Button size="lg" disabled={updates.length === 0} onClick={() => deploy({ title: `Cập nhật ${picked.length} skill`, changes: updates, onDone: () => setPicked(() => []) })}>
                {updates.length ? `Đưa ${updates.length} nơi lên bản mới nhất` : "Các skill đã chọn đều mới nhất"}
              </Button>
            </div>
          ) : (
            outdated.length > 0 && <Button size="lg" variant="outline" onClick={() => setPicked(() => outdated.map((r) => r.skill))}>Chọn {outdated.length} skill có bản mới</Button>
          )}
        </div>
        <div className="flex flex-wrap gap-2">
          <Select value={scope} onValueChange={(v) => go("ma-tran", v as string)} items={scopes}>
            <SelectTrigger aria-label="Phạm vi" className="min-w-36"><SelectValue /></SelectTrigger>
            <SelectContent>{scopes.map((s) => <SelectItem key={s.value} value={s.value}>{s.label}</SelectItem>)}</SelectContent>
          </Select>
          <Select value={mode} onValueChange={(v) => setShow(v as Show)} items={SHOW}>
            <SelectTrigger aria-label="Hiện những skill nào" className="min-w-36"><SelectValue /></SelectTrigger>
            <SelectContent>{SHOW.map((s) => <SelectItem key={s.value} value={s.value}>{s.label}</SelectItem>)}</SelectContent>
          </Select>
          <InputGroup className="min-w-44 flex-1 sm:max-w-64">
            <InputGroupAddon><SearchIcon aria-hidden /></InputGroupAddon>
            <InputGroupInput type="search" aria-label="Tìm skill" placeholder="Tìm skill" value={text} onChange={(e) => setText(e.target.value)} />
          </InputGroup>
          <span className="self-center text-sm tabular-nums text-muted-foreground" aria-live="polite">{num(rows.length)} skill</span>
        </div>
      </div>
      {board.error && <div className="px-4 sm:px-8 lg:px-10"><Problem error={board.error} retry={() => board.refetch()} /></div>}
      {!board.data && !board.error && <div className="px-4 sm:px-8 lg:px-10"><Skeleton className="h-96" /></div>}
      {board.data && <Grid agents={board.data.agents} rows={rows} picked={picked} setPicked={setPicked} />}
      <Legend />
    </div>
  )
}

function Grid({ agents, rows, picked, setPicked }: { agents: string[]; rows: BoardRow[]; picked: string[]; setPicked: (f: (p: string[]) => string[]) => void }) {
  const box = useRef<HTMLDivElement>(null)
  const list = useVirtualizer({ count: rows.length, getScrollElement: () => box.current, estimateSize: () => 56, overscan: 6 })
  const columns = { gridTemplateColumns: `clamp(9.5rem, 34vw, 26rem) repeat(${agents.length}, minmax(5.25rem, 7.5rem)) 1rem` }
  if (rows.length === 0) return <p className="flex-1 px-4 py-8 text-sm text-muted-foreground sm:px-8 lg:px-10">Không có skill nào khớp với bộ lọc này.</p>
  return (
    <div ref={box} className="scroll-quiet min-h-0 flex-1 overflow-auto border-t" tabIndex={0} role="region" aria-label="Bảng skill theo ADE">
      <div role="table" aria-rowcount={rows.length + 1} aria-colcount={agents.length + 1} className="min-w-max">
        <div role="row" className="sticky top-0 z-20 grid border-b bg-background" style={columns}>
          <span role="columnheader" className="sticky left-0 z-10 bg-background py-2.5 pl-4 text-[0.8125rem] font-semibold sm:pl-8 lg:pl-10">Skill</span>
          {agents.map((a) => <span key={a} role="columnheader" className="narrow py-2.5 text-center text-[0.8125rem] font-semibold whitespace-nowrap">{agentName(a)}</span>)}
        </div>
        <div role="rowgroup" className="relative" style={{ height: list.getTotalSize() }}>
          {list.getVirtualItems().map((v) => {
            const r = rows[v.index] as BoardRow
            return (
              <div key={r.skill} role="row" aria-rowindex={v.index + 2} className="group absolute inset-x-0 top-0 grid border-b hover:bg-muted" style={{ ...columns, height: v.size, transform: `translateY(${v.start}px)` }}>
                <span role="rowheader" className="sticky left-0 z-10 flex min-w-0 items-center gap-3 bg-background pr-3 pl-4 group-hover:bg-muted sm:pl-8 lg:pl-10">
                  {r.latest && <input type="checkbox" aria-label={`Chọn ${r.skill}`} className="size-4 shrink-0 accent-foreground" checked={picked.includes(r.skill)} onChange={(e) => setPicked((p) => (e.target.checked ? [...p, r.skill] : p.filter((x) => x !== r.skill)))} />}
                  <a href={href("kho", r.skill)} className="line-clamp-2 min-w-0 rounded-sm text-sm leading-snug break-words font-medium underline-offset-4 outline-none hover:underline focus-visible:ring-3 focus-visible:ring-ring/50">{r.skill}</a>
                </span>
                {r.cells.map((c) => <BoardMask key={c.agent} cell={c} skill={r.skill} />)}
              </div>
            )
          })}
        </div>
      </div>
    </div>
  )
}

function describe(c: BoardCell) {
  const parts = [CELL[c.state].label]
  if (c.name) parts.push(c.name)
  if (c.load === "several") parts.push("ADE thấy nhiều bản")
  if (c.load === "unclear") parts.push("không rõ bản nào được chọn")
  if (c.newer) parts.push("có bản mới hơn")
  if (c.verdict) parts.push(c.verdict === "pass" ? "đã thử đạt" : "thử không đạt")
  return parts.join(", ")
}

function BoardMask({ cell: c, skill }: { cell: BoardCell; skill: string }) {
  const text = `${agentName(c.agent)}: ${describe(c)}`
  const loud = c.state === "drifted" || c.state === "missing" || c.state === "broken"
  const doubt = c.load === "several" || c.load === "unclear"
  const mark = loud ? "!" : doubt ? "?" : c.newer ? "↑" : c.verdict === "pass" ? "✓" : c.verdict === "fail" ? "×" : ""
  const tone = loud || mark === "×" ? TONE.bad : doubt ? TONE.warn : mark === "✓" ? TONE.ok : "text-foreground"
  return (
    <span role="cell" className="grid place-items-center group-hover:bg-muted">
      <a href={href("kho", skill)} aria-label={`${skill}, ${text}`} title={text} className="relative grid h-11 w-14 place-items-center rounded-md outline-none focus-visible:ring-3 focus-visible:ring-ring/50">
        {c.digest && c.state !== "missing" ? (
          <TurningMask digest={c.digest} bare={!c.name} size={c.state === "inherited" ? 24 : 38} />
        ) : c.state === "missing" ? (
          <span className="h-8 w-6.5 rounded-[45%] border-2 border-dashed border-bad/70" />
        ) : c.state === "broken" ? null : (
          <span aria-hidden className="size-1 rounded-full bg-input" />
        )}
        {mark && <span aria-hidden className={cn("absolute top-0 right-0 grid size-4.5 place-items-center rounded-full border bg-card text-[0.6875rem] leading-none font-bold", tone)}>{mark}</span>}
      </a>
    </span>
  )
}

function Legend() {
  const item = (mark: string, tone: string, label: string) => (
    <span className="inline-flex items-center gap-1.5 whitespace-nowrap">
      <span aria-hidden className={cn("grid size-4.5 place-items-center rounded-full border bg-card text-[0.6875rem] font-bold", tone)}>{mark}</span>
      {label}
    </span>
  )
  return (
    <div className="flex shrink-0 gap-x-5 overflow-x-auto border-t px-4 py-2.5 text-xs text-muted-foreground [scrollbar-width:none] sm:px-8 lg:px-10">
      {item("✓", TONE.ok, "Đã thử đạt")}
      {item("↑", "text-foreground", "Có bản mới hơn")}
      {item("?", TONE.warn, "ADE thấy nhiều bản")}
      {item("!", TONE.bad, "Bị sửa, mất hoặc hỏng")}
      <span className="whitespace-nowrap">Mặt nạ nhỏ: đọc từ thư mục khác</span>
    </div>
  )
}
