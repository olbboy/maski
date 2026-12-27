import type { Finding } from "@/bindings/Finding"
import type { SkillDetail } from "@/bindings/SkillDetail"
import { Nothing, Section, State } from "@/components/page"
import { agentName, lintText, RISK, ruleText } from "@/lib/copy"
import { num } from "@/lib/format"

export function Checks({ skill }: { skill: SkillDetail }) {
  const latest = skill.releases.find((r) => r.id === skill.row.latest?.id)
  // One line per problem, naming every ADE it concerns.
  const problems = new Map<string, { text: string; level: string; agents: string[] }>()
  for (const l of skill.lints) {
    for (const i of l.items) {
      const text = lintText(i)
      const p = problems.get(text) ?? { text, level: i.level, agents: [] }
      p.agents.push(l.agent)
      if (i.level === "error") p.level = "error"
      problems.set(text, p)
    }
  }
  const order = { error: 0, warning: 1, note: 2 } as Record<string, number>
  const list = [...problems.values()].sort((a, b) => (order[a.level] ?? 3) - (order[b.level] ?? 3))
  const findings = latest?.risk.findings ?? []
  const groups = new Map<string, Finding[]>()
  for (const f of findings) if (!f.example) groups.set(f.rule, [...(groups.get(f.rule) ?? []), f])
  const examples = findings.filter((f) => f.example).length
  return (
    <div className="flex flex-col gap-11">
      <Section title="ADE có nạp được không">
        {list.length === 0 ? (
          <State tone="ok">Không thấy lỗi định dạng nào trên các ADE của bạn</State>
        ) : (
          <ul>
            {list.map((p) => (
              <li key={p.text} className="border-t py-3">
                <State tone={p.level === "error" ? "bad" : p.level === "warning" ? "warn" : "quiet"} className="items-start leading-relaxed [&_svg]:mt-1">{p.text}</State>
                <p className="mt-0.5 pl-5 text-[0.8125rem] text-muted-foreground">{p.agents.length === skill.lints.length ? "Mọi ADE" : p.agents.map(agentName).join(", ")}</p>
              </li>
            ))}
          </ul>
        )}
      </Section>
      <Section title="Skill này làm được gì" note="Maski tìm các dấu hiệu trong chữ và mã. Đây là danh sách để đọc, không phải kết luận an toàn hay nguy hiểm.">
        {!latest ? (
          <Nothing title="Chưa có bản để kiểm tra">Ghi nhận skill trước, rồi kết quả hiện ở đây.</Nothing>
        ) : (
          <>
            <p className="mb-3 flex flex-wrap items-center gap-x-4 gap-y-1 text-sm">
              <State tone={RISK[latest.risk.level].tone}>{RISK[latest.risk.level].label}</State>
              <span className="text-muted-foreground">Đã đọc {num(latest.risk.filesRead)} trên {num(latest.risk.filesTotal)} file</span>
            </p>
            <ul>
              {[...groups].map(([rule, found]) => (
                <li key={rule} className="border-t py-3">
                  <details>
                    <summary className="flex min-h-7 cursor-pointer items-center gap-3 rounded-md text-sm font-medium outline-none focus-visible:ring-3 focus-visible:ring-ring/50">
                      <span className="flex-1">{ruleText(rule)}</span>
                      <span className="text-[0.8125rem] font-normal tabular-nums text-muted-foreground">{found.length} chỗ</span>
                    </summary>
                    <ul className="mt-2 flex flex-col gap-2">
                      {found.slice(0, 20).map((f) => (
                        <li key={`${f.path}:${f.line}`} className="min-w-0 text-xs">
                          <span className="font-mono text-muted-foreground">{f.path}{f.line > 0 && `:${f.line}`}</span>
                          {f.excerpt && <code className="mt-0.5 block font-mono break-words">{f.excerpt}</code>}
                        </li>
                      ))}
                    </ul>
                  </details>
                </li>
              ))}
            </ul>
            {examples > 0 && <p className="mt-3 text-[0.8125rem] text-muted-foreground">Bỏ ra ngoài {examples} chỗ nằm trong ví dụ hoặc câu cấm.</p>}
            {latest.risk.hosts.length > 0 && <p className="mt-3 text-[0.8125rem] leading-relaxed break-words text-muted-foreground">Địa chỉ được nhắc tới: {latest.risk.hosts.join(", ")}</p>}
            {latest.risk.notInspected.length > 0 && <p className="mt-3 text-[0.8125rem] leading-relaxed break-words text-warn">Chưa đọc được: {latest.risk.notInspected.slice(0, 8).join(", ")}</p>}
          </>
        )}
      </Section>
    </div>
  )
}
