import { CircleAlertIcon, CircleCheckIcon, MinusIcon, TriangleAlertIcon } from "lucide-react"
import type { ReactNode } from "react"
import { Button } from "@/components/ui/button"
import { errorText, type Tone } from "@/lib/copy"
import type { CoreError } from "@/lib/core"
import { cn } from "@/lib/utils"

/** Page frame: one title, one sentence under it, actions on the right. */
export function Page({ title, lead, actions, children, className }: { title: ReactNode; lead?: ReactNode; actions?: ReactNode; children?: ReactNode; className?: string }) {
  return (
    <div className={cn("mx-auto w-full max-w-[76rem] px-4 pt-6 pb-16 sm:px-8 lg:px-10 lg:pt-12", className)}>
      <header className="flex flex-col gap-5 md:flex-row md:items-end md:justify-between md:gap-10">
        <div className="min-w-0 max-w-[46rem]">
          <h1 className="title text-balance text-[1.75rem] sm:text-[2.125rem] lg:text-[2.375rem]">{title}</h1>
          {lead && <p className="mt-3 max-w-[60ch] text-pretty text-[0.9375rem] leading-relaxed text-muted-foreground">{lead}</p>}
        </div>
        {actions && <div className="flex shrink-0 flex-wrap items-center gap-2">{actions}</div>}
      </header>
      {children}
    </div>
  )
}

export function Section({ title, note, action, children, className }: { title: ReactNode; note?: ReactNode; action?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <section className={className}>
      <div className="flex items-start justify-between gap-4">
        <div className="min-w-0">
          <h2 className="text-[1.0625rem] leading-snug font-semibold">{title}</h2>
          {note && <p className="mt-1 max-w-[62ch] text-pretty text-sm leading-relaxed text-muted-foreground">{note}</p>}
        </div>
        {action}
      </div>
      <div className="mt-3">{children}</div>
    </section>
  )
}

const ICON = { ok: CircleCheckIcon, warn: TriangleAlertIcon, bad: CircleAlertIcon, quiet: MinusIcon }
export const TONE: Record<Tone, string> = { ok: "text-ok", warn: "text-warn", bad: "text-bad", quiet: "text-muted-foreground" }

/** A state is always an icon shape plus words, so it reads without colour. */
export function State({ tone, children, className }: { tone: Tone; children: ReactNode; className?: string }) {
  const Icon = ICON[tone]
  return (
    <span className={cn("inline-flex items-center gap-1.5 text-[0.8125rem] font-medium", TONE[tone], className)}>
      <Icon aria-hidden className="size-3.5 shrink-0" strokeWidth={2.25} />
      {children}
    </span>
  )
}

export function Problem({ error, retry }: { error: CoreError; retry?: () => void }) {
  const t = errorText(error)
  return (
    <div role="alert" className="flex flex-col items-start gap-3 rounded-lg border border-bad/35 bg-card p-5">
      <State tone="bad">{t.title}</State>
      {t.help && <p className="text-sm break-words text-muted-foreground">{t.help}</p>}
      {retry && (
        <Button variant="outline" size="sm" onClick={retry}>
          Thử lại
        </Button>
      )}
    </div>
  )
}

export function Nothing({ title, children, action }: { title: string; children?: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-start gap-3 border-t py-5">
      <p className="text-sm font-semibold">{title}</p>
      {children && <p className="max-w-[56ch] text-sm leading-relaxed text-muted-foreground">{children}</p>}
      {action}
    </div>
  )
}
