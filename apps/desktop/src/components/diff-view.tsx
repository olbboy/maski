import type { ContentRef } from "@/bindings/ContentRef"
import type { FileDiff } from "@/bindings/FileDiff"
import { Problem } from "@/components/page"
import { Skeleton } from "@/components/ui/skeleton"
import { useCore } from "@/lib/queries"
import { cn } from "@/lib/utils"

const CHANGE = { added: "Thêm", removed: "Bỏ", modified: "Sửa" }

export function DiffView({ from, to }: { from: ContentRef; to: ContentRef }) {
  const diff = useCore("content.diff", { old: from, new: to })
  if (diff.error) return <Problem error={diff.error} />
  if (!diff.data) return <Skeleton className="h-40" />
  if (diff.data.length === 0) return <p className="text-sm text-muted-foreground">Hai bản giống hệt nhau.</p>
  return (
    <div className="flex flex-col gap-4">
      {diff.data.map((f) => (
        <FileBlock key={f.path} file={f} />
      ))}
    </div>
  )
}

function FileBlock({ file: f }: { file: FileDiff }) {
  return (
    <details open={f.path === "SKILL.md" || f.added + f.removed < 40} className="overflow-hidden rounded-lg border bg-card">
      <summary className="flex min-h-10 cursor-pointer items-center gap-3 px-3 text-sm outline-none focus-visible:ring-3 focus-visible:ring-ring/50">
        <span className="min-w-0 flex-1 truncate font-mono text-[0.8125rem]">{f.path}</span>
        <span className="text-xs text-muted-foreground">{CHANGE[f.change]}</span>
        {!f.opaque && (
          <span className="text-xs tabular-nums">
            <span className="text-ok">+{f.added}</span> <span className="text-bad">−{f.removed}</span>
          </span>
        )}
      </summary>
      {f.opaque ? (
        <p className="border-t px-3 py-3 text-sm text-muted-foreground">Không hiện được dạng chữ: file nhị phân, liên kết, hoặc quá lớn.</p>
      ) : (
        <div className="scroll-quiet overflow-x-auto border-t py-1 font-mono text-xs leading-5" tabIndex={0} role="region" aria-label={`Khác biệt trong ${f.path}`}>
          <div className="w-max min-w-full">
            {f.hunks.map((h, n) => (
              <div key={`${f.path}-${h[0]?.old}-${h[0]?.new}`} className={cn(n > 0 && "mt-1 border-t border-dashed pt-1")}>
                {h.map((l) => (
                  <div key={`${l.kind}${l.old}-${l.new}`} className={cn("flex pr-4", l.kind === "+" && "bg-ok/10", l.kind === "-" && "bg-bad/10")}>
                    <span aria-hidden className="w-11 shrink-0 pr-2 text-right text-muted-foreground select-none">{l.kind === "-" ? l.old : l.new}</span>
                    <span className={cn("w-4 shrink-0 select-none", l.kind === "+" && "text-ok", l.kind === "-" && "text-bad")}>{l.kind === "-" ? "−" : l.kind}</span>
                    <span className="whitespace-pre">{l.text || " "}</span>
                  </div>
                ))}
              </div>
            ))}
          </div>
          {f.truncated && <p className="px-3 pt-2 font-sans text-muted-foreground">File dài nên chỉ hiện phần đầu.</p>}
        </div>
      )}
    </details>
  )
}
