import { ArrowRightIcon } from "lucide-react"
import type { Deployment } from "@/bindings/Deployment"
import { Mask } from "@/components/mask"
import { when } from "@/lib/format"
import { href } from "@/lib/router"

/** What a deployment changed, as one face turning into another. */
export function Swap({ before, after, size = 24 }: { before: string | null; after: string | null; size?: number }) {
  const side = (d: string | null) =>
    d ? <Mask digest={d} size={size} /> : <span role="img" aria-label="không có gì" className="rounded-[50%] border border-dashed border-muted-foreground/60" style={{ width: size * 0.7, height: size * 0.9 }} />
  return (
    <span className="inline-flex items-center gap-1.5">
      {side(before)}
      <ArrowRightIcon aria-hidden className="size-3 text-muted-foreground" />
      {side(after)}
    </span>
  )
}

export function DeploymentLine({ deployment: d }: { deployment: Deployment }) {
  const first = d.items[0]
  const names = [...new Set(d.items.map((i) => i.change.skill))]
  return (
    <li className="border-t">
      <a href={href("lich-su")} className="flex items-center gap-3 py-2.5 text-sm underline-offset-4 hover:underline">
        {first && <Swap before={first.before.digest} after={first.after.digest} />}
        <span className="min-w-0 flex-1 truncate font-medium">{names.length > 1 ? `${names.length} skill` : names[0]}</span>
        <span className="shrink-0 text-xs text-muted-foreground">{when(d.createdAt)}</span>
      </a>
    </li>
  )
}
