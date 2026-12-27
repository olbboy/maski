import { useVirtualizer } from "@tanstack/react-virtual"
import { SearchIcon } from "lucide-react"
import { useEffect, useMemo, useRef, useState } from "react"
import type { Flag } from "@/bindings/Flag"
import type { SkillRow } from "@/bindings/SkillRow"
import { Mask } from "@/components/mask"
import { Problem, State } from "@/components/page"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { FLAG } from "@/lib/copy"
import { num, plain } from "@/lib/format"
import { useCore } from "@/lib/queries"
import { href, useHashQuery } from "@/lib/router"
import { cn } from "@/lib/utils"
import { SkillView } from "@/pages/skill"

type Filter = "all" | "kept" | "plugin" | Flag
const FILTERS: { value: Filter; label: string }[] = [
  { value: "all", label: "Mọi skill" },
  { value: "kept", label: "Đã ghi nhận" },
  ...(["untracked", "drifted", "missing", "candidate", "outdated", "ambiguous", "diverged", "broken", "malformed"] as Flag[]).map((f) => ({ value: f, label: FLAG[f].label })),
  { value: "plugin", label: "Đi kèm plugin" },
]
/** The most serious flag speaks for the row. */
const LOUD: Flag[] = ["drifted", "missing", "broken", "malformed", "candidate", "ambiguous", "diverged", "outdated"]

export default function LibraryPage({ skill, tab }: { skill?: string; tab?: string }) {
  const skills = useCore("skills")
  const asked = useHashQuery()
  const [filter, setFilter] = useState<Filter>("all")
  const [text, setText] = useState("")
  useEffect(() => {
    if (FILTERS.some((f) => f.value === asked)) setFilter(asked as Filter)
  }, [asked])
  const rows = useMemo(() => {
    const q = plain(text.trim())
    return (skills.data ?? []).filter((s) => {
      if (filter === "plugin" ? !s.plugin : s.plugin) return false
      if (filter === "kept" && s.releases === 0) return false
      if (filter !== "all" && filter !== "kept" && filter !== "plugin" && !s.flags.includes(filter)) return false
      return !q || plain(`${s.name} ${s.description}`).includes(q)
    })
  }, [skills.data, filter, text])

  return (
    <div className="flex h-full min-h-0">
      <section aria-label="Danh sách skill" className={cn("flex min-h-0 w-full shrink-0 flex-col lg:w-[23rem] lg:border-r", skill && "hidden lg:flex")}>
        <div className="flex flex-col gap-3 px-4 pt-6 pb-3 lg:pt-8">
          <div className="flex items-baseline justify-between">
            <h1 className="title text-[1.375rem]">Kho skill</h1>
            <span className="text-sm tabular-nums text-muted-foreground" aria-live="polite">{num(rows.length)}</span>
          </div>
          <div className="flex gap-2">
            <InputGroup className="flex-1">
              <InputGroupAddon><SearchIcon aria-hidden /></InputGroupAddon>
              <InputGroupInput type="search" aria-label="Tìm trong kho" placeholder="Tìm theo tên, mô tả" value={text} onChange={(e) => setText(e.target.value)} />
            </InputGroup>
            <Select value={filter} onValueChange={(v) => setFilter(v as Filter)} items={FILTERS}>
              <SelectTrigger aria-label="Lọc" className="max-w-36"><SelectValue /></SelectTrigger>
              <SelectContent align="end">{FILTERS.map((f) => <SelectItem key={f.value} value={f.value}>{f.label}</SelectItem>)}</SelectContent>
            </Select>
          </div>
        </div>
        {skills.error && <div className="px-4"><Problem error={skills.error} retry={() => skills.refetch()} /></div>}
        {!skills.data && !skills.error && <div className="flex flex-col gap-3 px-4">{[1, 2, 3, 4, 5].map((n) => <Skeleton key={n} className="h-13" />)}</div>}
        {skills.data && rows.length === 0 && <p className="px-4 py-6 text-sm text-muted-foreground">Không có skill nào khớp. Thử bỏ bớt chữ hoặc chọn “Mọi skill”.</p>}
        <List rows={rows} current={skill} />
      </section>
      <section aria-label="Chi tiết" className={cn("min-h-0 min-w-0 flex-1 overflow-y-auto", !skill && "hidden lg:block")}>
        {skill ? <SkillView key={skill} name={skill} tab={tab} /> : <Pick rows={rows} />}
      </section>
    </div>
  )
}

function Pick({ rows }: { rows: SkillRow[] }) {
  return (
    <div className="grid h-full place-items-center px-10">
      <div className="flex max-w-sm flex-col items-center gap-5 text-center">
        <span className="flex">
          {rows.slice(0, 3).map((r, i) => (
            <Mask key={r.name} digest={r.variants[0]?.digest ?? r.latest?.digest} bare={!r.releases} size={92} className={cn(i === 1 ? "z-10 -mx-4" : "mt-4 opacity-60")} />
          ))}
        </span>
        <p className="text-[0.9375rem] leading-relaxed text-muted-foreground">Chọn một skill để xem nó đang ở đâu, có những bản nào, và bản nào đã thử trên ADE nào.</p>
      </div>
    </div>
  )
}

function List({ rows, current }: { rows: SkillRow[]; current?: string }) {
  const box = useRef<HTMLDivElement>(null)
  const list = useVirtualizer({ count: rows.length, getScrollElement: () => box.current, estimateSize: () => 64, overscan: 8 })
  const at = rows.findIndex((r) => r.name === current)
  // biome-ignore lint/correctness/useExhaustiveDependencies: only when another skill is opened
  useEffect(() => {
    if (at >= 0) list.scrollToIndex(at, { align: "auto" })
  }, [current])
  return (
    <div ref={box} className="scroll-quiet min-h-0 flex-1 overflow-y-auto border-t">
      <ul className="relative" style={{ height: list.getTotalSize() }}>
        {list.getVirtualItems().map((v) => {
          const s = rows[v.index] as SkillRow
          const loud = LOUD.find((f) => s.flags.includes(f))
          const on = s.name === current
          return (
            <li key={s.name} className="absolute inset-x-0 top-0" style={{ height: v.size, transform: `translateY(${v.start}px)` }}>
              <a href={href("kho", s.name)} aria-current={on ? "true" : undefined} className={cn("flex h-full items-center gap-3 border-b px-4 outline-none focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:ring-inset", on ? "bg-accent" : "hover:bg-muted")}>
                <Mask digest={s.latest?.digest ?? s.variants[0]?.digest} bare={!s.releases} size={34} />
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-sm font-semibold">{s.name}</span>
                  {loud ? <State tone={FLAG[loud].tone} className="text-xs font-normal [&_svg]:size-3">{FLAG[loud].label}</State> : <span className="block truncate text-xs leading-5 text-muted-foreground">{s.description || "Không có mô tả"}</span>}
                </span>
                {s.variants.length > 1 && (
                  <span className="flex -space-x-1.5">
                    {s.variants.slice(0, 3).map((x) => <Mask key={x.digest} digest={x.digest} bare={!x.release} size={20} />)}
                  </span>
                )}
              </a>
            </li>
          )
        })}
      </ul>
    </div>
  )
}
