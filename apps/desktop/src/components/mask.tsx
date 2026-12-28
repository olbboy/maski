import { animate } from "motion"
import { memo, useEffect, useLayoutEffect, useRef, useState } from "react"
import { face } from "@/lib/mask"
import { CELL, drawMask, loadMasks } from "@/lib/mask-paint"
import { cn } from "@/lib/utils"

type Props = {
  digest?: string | null
  /** Unpainted wood: this content has not been recorded yet. */
  bare?: boolean
  size?: number
  className?: string
}

/** The mask of one content, painted from its digest. `size` is the height. */
export const Mask = memo(function Mask({ digest, bare = false, size = 32, className }: Props) {
  const box = useRef<HTMLCanvasElement>(null)
  const width = Math.round((size * CELL.w) / CELL.h)
  useLayoutEffect(() => {
    let gone = false
    const draw = () => {
      if (gone || !box.current) return true
      const scale = Math.min(window.devicePixelRatio || 1, CELL.h / size)
      return drawMask(box.current, face(digest ?? ""), bare, Math.round(width * scale), Math.round(size * scale))
    }
    if (!draw()) loadMasks().then(draw)
    return () => {
      gone = true
    }
  }, [digest, bare, size, width])
  return <canvas ref={box} aria-hidden className={cn("shrink-0", className)} style={{ width, height: size }} />
})

/** Changes faces with one fast turn, the way a performer swaps masks. */
export function TurningMask({ digest, bare, size, className, delay = 0 }: Props & { delay?: number }) {
  const [shown, setShown] = useState({ digest, bare })
  const box = useRef<HTMLSpanElement>(null)
  useEffect(() => {
    if (shown.digest === digest && shown.bare === bare) return
    const el = box.current
    if (!el || matchMedia("(prefers-reduced-motion: reduce)").matches) {
      setShown({ digest, bare })
      return
    }
    let stopped = false
    const away = animate(el, { rotateY: 90 }, { duration: 0.13, delay, ease: [0.5, 0, 0.9, 0.4] })
    away.then(() => {
      if (stopped) return
      setShown({ digest, bare })
      animate(el, { rotateY: [-90, 0] }, { duration: 0.3, ease: [0.16, 1, 0.3, 1] })
    })
    return () => {
      stopped = true
      away.stop()
    }
  }, [digest, bare, delay, shown])
  return (
    <span ref={box} className={cn("inline-flex", className)} style={{ transformPerspective: 400 } as never}>
      <Mask digest={shown.digest} bare={shown.bare} size={size} />
    </span>
  )
}

/** Different contents of one skill, side by side. */
export function MaskRow({ items, size = 24, max = 5 }: { items: { digest: string; release: unknown }[]; size?: number; max?: number }) {
  const rest = items.length - max
  return (
    <span className="flex items-center gap-1">
      {items.slice(0, max).map((v) => (
        <Mask key={v.digest} digest={v.digest} size={size} bare={!v.release} />
      ))}
      {rest > 0 && <span className="ml-0.5 text-xs tabular-nums text-muted-foreground">+{rest}</span>}
    </span>
  )
}
