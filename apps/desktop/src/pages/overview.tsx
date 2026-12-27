import { ChevronRightIcon, Undo2Icon } from "lucide-react"
import { useEffect, useMemo, useRef, useState } from "react"
import { toast } from "sonner"
import type { AttentionGroup } from "@/bindings/AttentionGroup"
import type { Flag } from "@/bindings/Flag"
import type { Overview } from "@/bindings/Overview"
import type { SkillRow } from "@/bindings/SkillRow"
import { DeploymentLine } from "@/components/deployment-line"
import { MaskRow, TurningMask } from "@/components/mask"
import { Page, Problem, Section, State } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Skeleton } from "@/components/ui/skeleton"
import { agentName, FLAG } from "@/lib/copy"
import { num } from "@/lib/format"
import { useAct, useCore } from "@/lib/queries"
import { href } from "@/lib/router"
import { cn } from "@/lib/utils"

const ORDER: Flag[] = ["drifted", "missing", "candidate", "ambiguous", "diverged", "broken", "malformed", "outdated"]

export function OverviewPage() {
  const overview = useCore("overview")
  const skills = useCore("skills")
  const own = useMemo(() => (skills.data ?? []).filter((s) => !s.plugin), [skills.data])
  const fresh = useMemo(() => own.filter((s) => s.flags.includes("untracked")).map((s) => s.name), [own])
  const adopt = useAct("adopt", (n) => toast.success(`Đã giữ ${num(n)} vị trí vào kho`, { description: "Từ giờ, sửa tay ở đâu Maski cũng nhận ra." }))

  if (overview.error) return <Page title="Tổng quan"><div className="mt-8"><Problem error={overview.error} retry={() => overview.refetch()} /></div></Page>
  const o = overview.data
  if (!o) return <Loading />
  const firstRun = o.tracked === 0 && o.skills > 0
  // Before anything is recorded, differing copies are the story; after that, what broke comes first.
  const order = firstRun ? (["diverged", ...ORDER.filter((f) => f !== "diverged")] as Flag[]) : ORDER
  const groups = order.map((f) => o.attention.find((g) => g.flag === f)).filter((g): g is AttentionGroup => !!g)
  return (
    <Page
      title={headline(o, groups)}
      lead={
        firstRun
          ? `Maski tìm thấy ${num(o.skills)} skill nằm ở ${num(o.places)} thư mục. Ghi nhận để giữ lại từng bản đang có; thư mục của ADE không bị đụng tới.`
          : `${num(o.skills)} skill ở ${num(o.places)} thư mục. Maski đang giữ bản của ${num(o.tracked)} skill.`
      }
      actions={
        fresh.length > 0 && (
          <Button size="lg" variant={firstRun ? "default" : "outline"} disabled={adopt.isPending} onClick={() => adopt.mutate({ skills: fresh })}>
            {adopt.isPending ? "Đang ghi nhận" : `Ghi nhận ${num(fresh.length)} skill`}
          </Button>
        )
      }
    >
      <Wall skills={own} />
      {o.stuck.length > 0 && (
        <div className="mt-10 rounded-lg border border-bad/40 bg-card p-5">
          <State tone="bad">Có lượt triển khai bị ngắt giữa chừng và chưa tự trả lại được</State>
          <a className="mt-2 block text-sm underline underline-offset-4" href={href("lich-su")}>Xem thư mục nào đang vướng</a>
        </div>
      )}
      <div className="mt-12 grid gap-x-16 gap-y-12 lg:grid-cols-[minmax(0,1fr)_17rem]">
        <div className="flex flex-col gap-11">
          {groups.length === 0 && <State tone="ok" className="text-base">Không có gì cần xử lý</State>}
          {groups.map((g) => (
            <Group key={g.flag} group={g} skills={own} />
          ))}
        </div>
        <div className="flex flex-col gap-11">
          <Section title="ADE trên máy">
            <ul>
              {o.agents.filter((a) => a.present && a.id !== "shared").map((a) => (
                <li key={a.id} className="flex items-baseline justify-between gap-3 border-t py-2 text-sm">
                  {agentName(a.id)}
                  <span className="tabular-nums text-muted-foreground">{num(a.skills)} skill</span>
                </li>
              ))}
            </ul>
          </Section>
          {o.recent.length > 0 && (
            <Section title="Vừa triển khai">
              <ul>{o.recent.slice(0, 4).map((d) => <DeploymentLine key={d.id} deployment={d} />)}</ul>
              <a href={href("lich-su")} className="mt-3 inline-flex items-center gap-1.5 text-sm font-medium underline-offset-4 hover:underline">
                <Undo2Icon aria-hidden className="size-3.5" /> Xem lịch sử và quay lui
              </a>
            </Section>
          )}
        </div>
      </div>
    </Page>
  )
}

function headline(o: Overview, groups: AttentionGroup[]) {
  if (o.skills === 0) return "Chưa thấy skill nào trên máy"
  const top = groups[0]
  if (!top) return o.tracked === 0 ? "Chưa ghi nhận skill nào" : "Mọi skill đều đúng bản"
  const n = top.entries.length
  return n === 1 ? FLAG[top.flag].one : FLAG[top.flag].many(n)
}

function Group({ group, skills }: { group: AttentionGroup; skills: SkillRow[] }) {
  const info = FLAG[group.flag]
  const rows = group.entries.map((e) => skills.find((s) => s.name === e.skill)).filter((s): s is SkillRow => !!s)
  const shown = rows.slice(0, 5)
  return (
    <Section title={<State tone={info.tone} className="text-[1.0625rem] font-semibold [&_svg]:size-4">{info.label}</State>} note={info.why} action={<span className="pt-0.5 text-sm tabular-nums text-muted-foreground">{num(rows.length)}</span>}>
      <ul>
        {shown.map((s) => (
          <li key={s.name} className="border-t">
            <a href={href("kho", s.name)} className="group flex min-h-13 items-center gap-4 rounded-md py-2 outline-none focus-visible:ring-3 focus-visible:ring-ring/50">
              <span className="min-w-0 flex-1 truncate text-[0.9375rem] font-medium underline-offset-4 group-hover:underline">{s.name}</span>
              <span className="hidden text-sm tabular-nums text-muted-foreground sm:inline">
                {s.variants.length > 1 ? `${s.variants.length} bản, ${num(s.places)} thư mục` : `${num(s.places)} thư mục`}
              </span>
              <MaskRow items={s.variants} size={34} max={4} />
              <ChevronRightIcon aria-hidden className="size-4 text-muted-foreground" />
            </a>
          </li>
        ))}
      </ul>
      {rows.length > shown.length && (
        <a href={`${href("kho")}?${group.flag}`} className="inline-flex border-t pt-3 text-sm font-medium underline-offset-4 hover:underline">
          Xem cả {num(rows.length)} skill
        </a>
      )}
    </Section>
  )
}

const GAP = 12
/** Mask width for its height. */
const SLIM = 0.77

/** The fewest rows that show everyone at a comfortable size; past that, a full grid of small faces. */
function layout(count: number, width: number) {
  for (let rows = 1; rows <= 3; rows++) {
    const columns = Math.ceil(count / rows)
    const size = Math.min(104, ((width + GAP) / columns - GAP) / SLIM)
    if (size >= 60) return { columns, size, shown: count }
  }
  const columns = Math.max(1, Math.floor((width + GAP) / (46 * SLIM + GAP)))
  return { columns, size: 46, shown: columns * (columns < 12 ? 5 : 4) }
}

/** Every skill as a face: painted when Maski keeps its version, bare wood when not. */
function Wall({ skills }: { skills: SkillRow[] }) {
  const box = useRef<HTMLUListElement>(null)
  const [width, setWidth] = useState(0)
  // biome-ignore lint/correctness/useExhaustiveDependencies: the list is only on the page once there are skills
  useEffect(() => {
    if (!box.current) return
    const o = new ResizeObserver(([e]) => e && setWidth(e.contentRect.width))
    o.observe(box.current)
    return () => o.disconnect()
  }, [skills.length === 0])
  const sorted = useMemo(() => {
    const weight = (s: SkillRow) => Math.min(...s.flags.map((f) => ORDER.indexOf(f)).map((i) => (i < 0 ? 99 : i)), 99)
    return [...skills].sort((a, b) => weight(a) - weight(b) || b.places - a.places)
  }, [skills])
  const plan = layout(skills.length, width)
  const shown = width ? sorted.slice(0, plan.shown) : []
  const kept = skills.filter((s) => s.releases > 0).length
  if (skills.length === 0) return null
  return (
    <figure className="mt-9">
      <ul ref={box} className={cn("grid gap-x-3 gap-y-2.5", skills.length > shown.length && "justify-between")} style={{ gridTemplateColumns: `repeat(${plan.columns}, ${Math.floor(plan.size * SLIM)}px)` }}>
        {shown.map((s, i) => (
          <li key={s.name}>
            <a href={href("kho", s.name)} aria-label={s.name} title={s.name} className="block rounded-lg outline-none transition-transform duration-200 ease-out hover:-translate-y-0.5 focus-visible:ring-3 focus-visible:ring-ring/60">
              <TurningMask digest={s.variants[0]?.digest ?? s.latest?.digest} bare={s.releases === 0} size={plan.size} delay={(i % 60) * 0.012} />
            </a>
          </li>
        ))}
      </ul>
      <figcaption className="mt-4 text-[0.8125rem] leading-relaxed text-muted-foreground">
        Mỗi nội dung skill có một mặt nạ riêng, đổi một chữ là đổi mặt.{" "}
        {kept < skills.length ? "Mặt nạ mộc là skill chưa ghi nhận." : "Tất cả đã được ghi nhận."}
        {skills.length > shown.length && ` Đang hiện ${num(shown.length)} trong ${num(skills.length)}.`}
      </figcaption>
    </figure>
  )
}

function Loading() {
  return (
    <div className="mx-auto w-full max-w-[76rem] px-4 pt-6 sm:px-8 lg:px-10 lg:pt-12" role="status" aria-label="Đang quét máy">
      <Skeleton className="h-10 w-3/4 max-w-xl" />
      <Skeleton className="mt-4 h-5 w-1/2 max-w-sm" />
      <Skeleton className="mt-9 h-48 w-full" />
    </div>
  )
}
