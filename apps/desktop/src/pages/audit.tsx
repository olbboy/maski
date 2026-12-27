import { useMemo, useState } from "react"
import type { Budget } from "@/bindings/Budget"
import type { SkillLint } from "@/bindings/SkillLint"
import { Nothing, Page, Problem, Section, State } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Skeleton } from "@/components/ui/skeleton"
import { agentName, lintText, RISK, ruleText } from "@/lib/copy"
import { num } from "@/lib/format"
import { useCore } from "@/lib/queries"
import { href } from "@/lib/router"
import { cn } from "@/lib/utils"

const link = "font-medium underline-offset-4 outline-none hover:underline focus-visible:underline"

export default function AuditPage() {
  const audit = useCore("audit")
  const a = audit.data
  const over = (a?.budgets ?? []).filter((b) => b.limit && b.tokens > b.limit)
  const worst = [...over].sort((x, y) => y.tokens / (y.limit ?? 1) - x.tokens / (x.limit ?? 1))[0]
  return (
    <Page
      title={!a ? "Kiểm tra" : worst ? `${agentName(worst.agent)} đang mang quá nhiều skill` : "Danh sách skill vừa mức ở mọi ADE"}
      lead="Mỗi phiên mới, ADE nạp tên và mô tả của mọi skill trước khi bạn gõ chữ nào. Danh sách quá dài thì phần cuối bị cắt, và skill bị cắt sẽ không bao giờ tự chạy."
    >
      {audit.error && <div className="mt-8"><Problem error={audit.error} retry={() => audit.refetch()} /></div>}
      {!a && !audit.error && (
        <div className="mt-10" role="status">
          <p className="mb-4 text-sm text-muted-foreground">Đang đọc từng skill, mất vài giây.</p>
          <Skeleton className="h-64" />
        </div>
      )}
      {a && (
        <div className="mt-11 flex flex-col gap-14">
          <Section title="Phần mở đầu mỗi phiên" note="Số token là ước lượng từ độ dài chữ. Vạch đứng là mức mà nhà làm ADE công bố, nếu có.">
            <Budgets list={a.budgets} usageRead={a.usageRead} />
          </Section>
          <Risks list={a.risks} scanned={a.scanned} notRead={a.notRead} />
          <Lints list={a.lints} />
          <Section title="Skill dễ bị gọi nhầm" note="Mô tả của hai skill dùng chung nhiều từ, nên ADE có thể chọn cái này khi bạn cần cái kia.">
            {a.overlaps.length === 0 ? (
              <State tone="ok">Không thấy cặp nào giống nhau đáng kể</State>
            ) : (
              <More items={a.overlaps} first={8}>
                {(o) => (
                  <li key={`${o.a}|${o.b}`} className="border-t py-3">
                    <p className="text-sm"><a className={link} href={href("kho", o.a)}>{o.a}</a> <span className="text-muted-foreground">và</span> <a className={link} href={href("kho", o.b)}>{o.b}</a></p>
                    <p className="mt-0.5 text-[0.8125rem] leading-relaxed text-muted-foreground">Cùng nói về: {o.words.slice(0, 7).join(", ")}</p>
                  </li>
                )}
              </More>
            )}
          </Section>
        </div>
      )}
    </Page>
  )
}

function More<T>({ items, first, children }: { items: T[]; first: number; children: (t: T) => React.ReactNode }) {
  const [all, setAll] = useState(false)
  return (
    <>
      <ul>{(all ? items : items.slice(0, first)).map(children)}</ul>
      {items.length > first && !all && <Button variant="outline" size="sm" className="mt-4" onClick={() => setAll(true)}>Hiện cả {num(items.length)}</Button>}
    </>
  )
}

const beyond = (x: number) => (x < 2 ? `vượt ${Math.max(1, Math.round((x - 1) * 100))}%` : `gấp ${num(Math.round(x))} lần`)

function Budgets({ list, usageRead }: { list: Budget[]; usageRead: boolean }) {
  const sorted = [...list].filter((b) => b.skills > 0).sort((a, b) => b.tokens - a.tokens)
  const top = Math.max(...sorted.map((b) => Math.max(b.tokens, b.limit ?? 0)), 1)
  if (sorted.length === 0) return <Nothing title="Chưa có ADE nào có skill" />
  return (
    <ul>
      {sorted.map((b) => {
        const over = !!b.limit && b.tokens > b.limit
        return (
          <li key={b.agent} className="border-t py-3.5">
            <details>
              <summary className="grid cursor-pointer grid-cols-[minmax(0,1fr)_auto] items-center gap-x-5 gap-y-2 rounded-md outline-none focus-visible:ring-3 focus-visible:ring-ring/50 sm:grid-cols-[8.5rem_minmax(0,1fr)_7rem]">
                <span className="text-sm font-semibold">{agentName(b.agent)}</span>
                <span className="relative col-span-2 row-start-2 block h-3 sm:col-span-1 sm:row-start-auto">
                  <span className="absolute inset-y-0 left-0 rounded-xs bg-foreground/80" style={{ width: `${(Math.min(b.tokens, b.limit ?? b.tokens) / top) * 100}%` }} />
                  {over && <span className="absolute inset-y-0 rounded-r-xs bg-warn" style={{ left: `${((b.limit ?? 0) / top) * 100}%`, width: `${((b.tokens - (b.limit ?? 0)) / top) * 100}%` }} />}
                  {b.limit && <span className="absolute -inset-y-1 w-0.5 bg-foreground ring-2 ring-background" style={{ left: `${(b.limit / top) * 100}%` }} />}
                </span>
                <span className="text-right text-sm font-medium tabular-nums">{num(b.tokens)} token</span>
                <span className={cn("col-span-2 text-[0.8125rem] text-muted-foreground sm:col-start-2")}>
                  {num(b.skills)} skill{b.limit ? `. Mức công bố ${num(b.limit)} token${over ? `, ${beyond(b.tokens / b.limit)}` : ""}` : ". Không có mức công bố"}
                </span>
              </summary>
              <div className="mt-3 sm:ml-[9.75rem]">
                <p className="mb-1 text-[0.8125rem] font-medium">Chiếm nhiều nhất</p>
                <ul className="grid gap-x-8 sm:grid-cols-2">
                  {b.heaviest.map((c) => (
                    <li key={c.skill} className="flex items-baseline justify-between gap-3 py-1 text-[0.8125rem]">
                      <a className={cn(link, "truncate")} href={href("kho", c.skill)}>{c.skill}</a>
                      <span className="shrink-0 tabular-nums text-muted-foreground">{num(c.tokens)}{usageRead && c.uses !== null && `, gọi ${num(c.uses)} lần`}</span>
                    </li>
                  ))}
                </ul>
              </div>
            </details>
          </li>
        )
      })}
    </ul>
  )
}

function Risks({ list, scanned, notRead }: { list: import("@/bindings/SkillRisk").SkillRisk[]; scanned: number; notRead: string[] }) {
  const high = list.filter((r) => r.report.level === "high")
  const review = list.filter((r) => r.report.level === "review")
  return (
    <Section title={high.length ? `${num(high.length)} nội dung nên đọc trước khi dùng tiếp` : "Không thấy dấu hiệu nặng nào"} note={`Đã quét ${num(scanned)} nội dung. Maski tìm dấu hiệu trong chữ và mã; phần lớn skill bị nêu ở đây vẫn lành, nhưng bạn nên là người kết luận.`}>
      <More items={high} first={8}>
        {(r) => (
          <li key={r.digest} className="border-t py-3">
            <p className="flex flex-wrap items-center gap-x-3 text-sm"><a className={link} href={href("kho", r.skill, "kiem-tra")}>{r.skill}</a><State tone={RISK.high.tone}>{RISK.high.label}</State></p>
            <p className="mt-0.5 text-[0.8125rem] leading-relaxed text-muted-foreground">{[...new Set(r.report.findings.filter((f) => f.level === "high").map((f) => ruleText(f)))].join("; ")}</p>
          </li>
        )}
      </More>
      {review.length > 0 && <p className="mt-4 text-[0.8125rem] leading-relaxed text-muted-foreground">Thêm {num(review.length)} nội dung có việc đáng chú ý nhưng thường gặp, như chạy lệnh hoặc gọi mạng. Xem ở thẻ Kiểm tra của từng skill.</p>}
      {notRead.length > 0 && (
        <details className="mt-3 text-[0.8125rem] text-warn">
          <summary className="cursor-pointer">Chưa đọc được {num(notRead.length)} thư mục</summary>
          <ul className="mt-2 text-muted-foreground">{notRead.map((p) => <li key={p} className="font-mono text-xs break-all">{p}</li>)}</ul>
        </details>
      )}
    </Section>
  )
}

function Lints({ list }: { list: SkillLint[] }) {
  const groups = useMemo(() => {
    const m = new Map<string, SkillLint[]>()
    for (const l of list) if (l.item.level !== "note") m.set(l.item.code, [...(m.get(l.item.code) ?? []), l])
    return [...m.values()].sort((a, b) => Number(b[0]?.item.level === "error") - Number(a[0]?.item.level === "error") || b.length - a.length)
  }, [list])
  return (
    <Section title="Skill viết sai định dạng" note="Lỗi nghĩa là có ADE không nạp được hoặc nạp thiếu.">
      {groups.length === 0 ? (
        <State tone="ok">Mọi skill đều đúng định dạng</State>
      ) : (
        <ul>
          {groups.map((g) => {
            const one = g[0] as SkillLint
            return (
              <li key={one.item.code} className="border-t py-3">
                <details>
                  <summary className="flex cursor-pointer items-start gap-3 rounded-md outline-none focus-visible:ring-3 focus-visible:ring-ring/50">
                    <State tone={one.item.level === "error" ? "bad" : "warn"} className="min-w-0 flex-1 items-start text-sm leading-relaxed [&_svg]:mt-1">{lintText(one.item)}</State>
                    <span className="pt-0.5 text-[0.8125rem] tabular-nums text-muted-foreground">{num(new Set(g.map((l) => l.skill)).size)} skill</span>
                  </summary>
                  <p className="mt-2 pl-5 text-[0.8125rem] leading-loose">
                    {[...new Set(g.map((l) => l.skill))].slice(0, 60).map((s) => <a key={s} className="mr-4 inline-block underline-offset-4 hover:underline" href={href("kho", s, "kiem-tra")}>{s}</a>)}
                  </p>
                </details>
              </li>
            )
          })}
        </ul>
      )}
    </Section>
  )
}
