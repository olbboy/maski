import { useQueryClient } from "@tanstack/react-query"
import { ActivityIcon, EllipsisIcon, GitPullRequestArrowIcon, Grid3x3Icon, HistoryIcon, HouseIcon, LibraryIcon, RefreshCwIcon, SearchIcon, SettingsIcon } from "lucide-react"
import { type ReactNode, useEffect, useRef, useState } from "react"
import { CommandPalette } from "@/components/command-palette"
import { Mask } from "@/components/mask"
import { Button } from "@/components/ui/button"
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from "@/components/ui/dropdown-menu"
import { core, inApp } from "@/lib/core"
import { useAct, useCore } from "@/lib/queries"
import { go, href, useRoute } from "@/lib/router"
import { cn } from "@/lib/utils"

const NAV = [
  { id: "", label: "Tổng quan", icon: HouseIcon },
  { id: "kho", label: "Kho skill", icon: LibraryIcon },
  { id: "ma-tran", label: "Ma trận", icon: Grid3x3Icon },
  { id: "cap-nhat", label: "Cập nhật", icon: GitPullRequestArrowIcon },
  { id: "kiem-tra", label: "Kiểm tra", icon: ActivityIcon },
  { id: "lich-su", label: "Lịch sử", icon: HistoryIcon },
  { id: "cai-dat", label: "Cài đặt", icon: SettingsIcon },
] as const

const isMac = navigator.platform.startsWith("Mac")
/** Digest whose face is the app's own mark. */
export const LOGO = "0001020300040001020001ff"

export function AppShell({ children }: { children: ReactNode }) {
  const page = useRoute()[0] ?? ""
  const [palette, setPalette] = useState(false)
  const client = useQueryClient()
  const scan = useAct("scan")
  const overview = useCore("overview")
  const waiting = overview.data?.attention.find((g) => g.flag === "candidate")?.entries.length ?? 0
  const main = useRef<HTMLElement>(null)

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new page starts at the top
  useEffect(() => {
    main.current?.scrollTo(0, 0)
  }, [page])

  // Folders change while other tools are in front, so look again on return.
  useEffect(() => {
    let last = Date.now()
    const back = () => {
      if (document.visibilityState !== "visible" || Date.now() - last < 10_000) return
      last = Date.now()
      core("scan").then(
        () => client.invalidateQueries(),
        () => {},
      )
    }
    window.addEventListener("focus", back)
    return () => window.removeEventListener("focus", back)
  }, [client])

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault()
        setPalette((o) => !o)
      }
    }
    window.addEventListener("keydown", key)
    return () => window.removeEventListener("keydown", key)
  }, [])

  const link = (n: (typeof NAV)[number], compact: boolean) => {
    const on = page === n.id
    return (
      <a
        key={n.id}
        href={href(n.id)}
        aria-current={on ? "page" : undefined}
        className={cn(
          "relative flex items-center rounded-md outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
          compact ? "h-13 flex-1 flex-col justify-center gap-1 text-[0.6875rem]" : "h-9 gap-2.5 px-2.5 text-sm",
          on ? "font-semibold text-foreground" : "text-muted-foreground hover:text-foreground",
          on && !compact && "bg-accent",
        )}
      >
        <n.icon aria-hidden className={compact ? "size-5" : "size-4"} strokeWidth={on ? 2.25 : 1.75} />
        {n.id === "kho" && compact ? "Kho" : n.label}
        {n.id === "cap-nhat" && waiting > 0 && (
          <span className={cn("rounded-full bg-primary px-1.5 text-[0.6875rem] leading-4.5 font-semibold tabular-nums text-primary-foreground", compact ? "absolute top-0.5 left-1/2 ml-1.5" : "ml-auto")}>
            {waiting}
            <span className="sr-only"> bản chờ xem</span>
          </span>
        )}
      </a>
    )
  }

  return (
    <div className="flex h-dvh flex-col md:flex-row">
      <button type="button" onClick={() => main.current?.focus()} className="sr-only z-50 rounded-md bg-primary text-sm text-primary-foreground focus:not-sr-only focus:absolute focus:top-3 focus:left-3 focus:min-h-11 focus:px-4">
        Tới nội dung chính
      </button>
      <header data-tauri-drag-region className={cn("hidden w-56 shrink-0 flex-col border-r bg-sidebar px-3 pb-3 md:flex", inApp && isMac ? "pt-11" : "pt-5")}>
        <div data-tauri-drag-region className="mb-5 flex items-center gap-2.5 px-2.5">
          <Mask digest={LOGO} size={26} />
          <span className="title text-lg">Maski</span>
        </div>
        <Button variant="outline" className="mb-4 w-full justify-start gap-2.5 px-2.5 font-normal text-muted-foreground" onClick={() => setPalette(true)}>
          <SearchIcon aria-hidden /> Tìm nhanh
          <kbd className="ml-auto font-sans text-xs">{isMac ? "⌘K" : "Ctrl K"}</kbd>
        </Button>
        <nav aria-label="Chính" className="flex flex-1 flex-col gap-0.5">
          {NAV.slice(0, 6).map((n) => link(n, false))}
          <span className="flex-1" />
          <Button variant="ghost" className="h-9 justify-start gap-2.5 px-2.5 font-normal text-muted-foreground" disabled={scan.isPending} onClick={() => scan.mutate({})}>
            <RefreshCwIcon aria-hidden className={cn(scan.isPending && "animate-spin")} strokeWidth={1.75} />
            {scan.isPending ? "Đang quét" : "Quét lại máy"}
          </Button>
          {link(NAV[6], false)}
        </nav>
      </header>

      <header data-tauri-drag-region className={cn("flex h-13 shrink-0 items-center gap-2.5 border-b bg-sidebar pr-2 md:hidden", inApp && isMac ? "pl-22" : "pl-4")}>
        <Mask digest={LOGO} size={24} />
        <span className="title flex-1 text-base">Maski</span>
        <Button variant="ghost" size="icon" aria-label="Quét lại máy" disabled={scan.isPending} onClick={() => scan.mutate({})}>
          <RefreshCwIcon className={cn(scan.isPending && "animate-spin")} />
        </Button>
        <Button variant="ghost" size="icon" aria-label="Tìm nhanh" onClick={() => setPalette(true)}>
          <SearchIcon />
        </Button>
      </header>

      <main ref={main} id="noi-dung" tabIndex={-1} className="min-h-0 min-w-0 flex-1 overflow-y-auto outline-none">
        {children}
      </main>

      <nav aria-label="Chính" className="flex shrink-0 border-t bg-sidebar px-1 pb-[env(safe-area-inset-bottom)] md:hidden">
        {NAV.slice(0, 4).map((n) => link(n, true))}
        <DropdownMenu>
          <DropdownMenuTrigger
            className={cn("flex h-13 flex-1 flex-col items-center justify-center gap-1 rounded-md text-[0.6875rem] outline-none focus-visible:ring-3 focus-visible:ring-ring/50", ["kiem-tra", "lich-su", "cai-dat"].includes(page) ? "font-semibold" : "text-muted-foreground")}
          >
            <EllipsisIcon aria-hidden className="size-5" />
            Thêm
          </DropdownMenuTrigger>
          <DropdownMenuContent side="top" align="end" className="w-48">
            {NAV.slice(4).map((n) => (
              <DropdownMenuItem key={n.id} className="h-11" onClick={() => go(n.id)}>
                <n.icon aria-hidden /> {n.label}
              </DropdownMenuItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>
      </nav>
      <CommandPalette open={palette} onOpenChange={setPalette} pages={NAV} />
    </div>
  )
}
