import { useState } from "react"
import Markdown from "react-markdown"
import remarkGfm from "remark-gfm"
import type { ContentRef } from "@/bindings/ContentRef"
import type { SkillDetail } from "@/bindings/SkillDetail"
import { Mask } from "@/components/mask"
import { Problem } from "@/components/page"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { bytes } from "@/lib/format"
import { useCore } from "@/lib/queries"
import { releaseName } from "@/lib/releases"
import { cn } from "@/lib/utils"

/** With `only`, shows that one version as plain text, so nothing hidden by formatting goes unread. */
export function Content({ skill, only }: { skill: SkillDetail; only?: string }) {
  const options = [
    ...skill.releases.map((r) => ({ key: r.id, digest: r.digest, label: releaseName(r), ref: { release: r.id } as ContentRef })),
    ...skill.row.variants.filter((v) => !v.release).map((v) => ({ key: v.path, digest: v.digest, label: `Trên đĩa: ${v.folders[0]}`, ref: { path: v.path } as ContentRef })),
  ]
  const [key, setKey] = useState(only ?? skill.row.latest?.id ?? options[0]?.key ?? "")
  const [path, setPath] = useState("SKILL.md")
  const chosen = options.find((o) => o.key === key) ?? options[0]
  const files = useCore("content.files", { of: chosen?.ref }, { enabled: !!chosen })
  const file = files.data?.some((f) => f.path === path) ? path : (files.data?.[0]?.path ?? "SKILL.md")
  const text = useCore("content.text", { of: chosen?.ref, path: file }, { enabled: !!files.data?.length })
  if (!chosen) return <p className="text-sm text-muted-foreground">Không có nội dung đọc được.</p>
  const list = [...(files.data ?? [])].sort((a, b) => Number(b.path === "SKILL.md") - Number(a.path === "SKILL.md"))
  return (
    <div className="flex flex-col gap-5">
      {!only && <Select value={chosen.key} onValueChange={(v) => setKey(v as string)} items={options.map((o) => ({ value: o.key, label: o.label }))}>
        <SelectTrigger aria-label="Bản đang xem" className="w-full sm:w-72"><SelectValue /></SelectTrigger>
        <SelectContent>{options.map((o) => <SelectItem key={o.key} value={o.key}><Mask digest={o.digest} size={20} /> {o.label}</SelectItem>)}</SelectContent>
      </Select>}
      {files.error && <Problem error={files.error} />}
      <div className="grid gap-6 md:grid-cols-[13rem_minmax(0,1fr)]">
        <nav aria-label="File trong skill" className="scroll-quiet flex max-h-40 flex-col overflow-y-auto md:max-h-[70dvh]">
          {list.slice(0, 300).map((f) => (
            <button key={f.path} type="button" aria-current={f.path === file ? "true" : undefined} onClick={() => setPath(f.path)} className={cn("flex min-h-8 pointer-coarse:min-h-11 shrink-0 items-center gap-2 rounded-md px-2 text-left font-mono text-xs outline-none focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:ring-inset", f.path === file ? "bg-accent font-medium" : "text-muted-foreground hover:text-foreground")}>
              <span className="min-w-0 flex-1 truncate" title={f.path}>{f.path}</span>
              <span className="shrink-0 font-sans text-[0.6875rem] tabular-nums">{bytes(f.size)}</span>
            </button>
          ))}
          {list.length > 300 && <p className="px-2 py-2 text-xs text-muted-foreground">và {list.length - 300} file nữa</p>}
        </nav>
        <div className="min-w-0">
          {text.error && <Problem error={text.error} />}
          {!text.data && !text.error && <Skeleton className="h-72" />}
          {text.data?.text === null && <p className="text-sm text-muted-foreground">File này không phải chữ hoặc quá lớn để hiện ({bytes(text.data.size)}).</p>}
          {text.data?.text != null && (file.endsWith(".md") && !only ? <Prose text={text.data.text} /> : <pre tabIndex={0} className={cn("scroll-quiet max-h-[70dvh] overflow-auto rounded-lg border bg-card p-4 font-mono text-xs leading-5", only && "break-words whitespace-pre-wrap")}>{text.data.text}</pre>)}
        </div>
      </div>
    </div>
  )
}

/** Skill text comes from anywhere: no HTML, no remote images, links are shown but go nowhere. */
function Prose({ text }: { text: string }) {
  const front = /^---\r?\n([\s\S]*?)\r?\n---\r?\n?/.exec(text)
  return (
    <article className="prose-skill">
      {front && <pre className="mb-6 rounded-lg bg-muted p-4 whitespace-pre-wrap">{front[1]}</pre>}
      <Markdown
        remarkPlugins={[remarkGfm]}
        components={{
          a: ({ children, href }) => <span className="underline decoration-dotted underline-offset-4" title={href}>{children}</span>,
          img: ({ alt }) => <span className="text-muted-foreground">[ảnh: {alt || "không có mô tả"}]</span>,
          table: ({ children }) => <div className="overflow-x-auto" tabIndex={0} role="region" aria-label="Bảng"><table>{children}</table></div>,
        }}
      >
        {front ? text.slice(front[0].length) : text}
      </Markdown>
    </article>
  )
}
