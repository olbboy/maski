import { animate } from "motion"
import { memo, useEffect, useRef, useState } from "react"
import { FACES, face } from "@/lib/mask"
import { cn } from "@/lib/utils"

const MIRROR = "matrix(-1 0 0 1 64 0)"

/** Clip shapes shared by every mask on the page. Rendered once. */
export function MaskDefs() {
  return (
    <svg aria-hidden width="0" height="0" className="absolute">
      <defs>
        {FACES.map((d, i) => (
          <clipPath key={d} id={`face-${i}`}>
            <path d={d} />
          </clipPath>
        ))}
      </defs>
    </svg>
  )
}

type Props = {
  digest?: string | null
  /** Unpainted wood: this content has not been recorded yet. */
  bare?: boolean
  size?: number
  className?: string
}

export const Mask = memo(function Mask({ digest, bare, size = 32, className }: Props) {
  const f = face(digest ?? "")
  const p = f.palette
  const small = size < 26
  const half = bare ? (
    <>
      <path d={f.brow} fill="var(--hollow)" />
      <path d={f.socket} fill="var(--carve)" />
      {!small && <path d={f.cheek} fill="none" stroke="var(--hollow)" strokeWidth="1.3" />}
      {!small && <path d={f.nose} fill="var(--hollow)" />}
      <path d={f.mouth} fill="var(--carve)" />
    </>
  ) : (
    <>
      {f.crown && <path d={f.crown} fill={p.second} />}
      <path d={f.cheek} fill={p.second} />
      <path d={f.socket} fill={p.socket} stroke={p.line} strokeWidth={small ? 2.6 : 1.6} />
      <circle cx="46" cy="38" r={small ? 4 : 3.1} fill={p.line} />
      <path d={f.brow} fill={p.line} />
      {!small && <path d={f.nose} fill={p.line} opacity=".9" />}
      {f.mark && <path d={f.mark} fill={p.accent} />}
      <path d={f.mouth} fill={p.line} />
      {f.teeth && !small && <path d="M32 61.2H38V63.8H32Z" fill={p.socket} />}
    </>
  )
  return (
    <svg
      aria-hidden
      viewBox="3 1 58 75"
      width={(size * 58) / 75}
      height={size}
      className={cn("shrink-0 overflow-visible", className)}
    >
      <g clipPath={`url(#face-${f.shape})`}>
        <path d={FACES[f.shape]} fill={bare ? "var(--wood)" : p.base} />
        {half}
        <g transform={MIRROR}>{half}</g>
      </g>
      <path
        d={FACES[f.shape]}
        fill="none"
        stroke={bare ? "var(--carve)" : "var(--mask-edge)"}
        strokeWidth={1.4}
      />
    </svg>
  )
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
