import { ArrowLeftIcon } from "lucide-react"
import { toast } from "sonner"
import { useDeploy } from "@/components/deploy-sheet"
import { MaskRow, TurningMask } from "@/components/mask"
import { Problem, State } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Skeleton } from "@/components/ui/skeleton"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { FLAG, RISK } from "@/lib/copy"
import { num } from "@/lib/format"
import { useAct, useCore } from "@/lib/queries"
import { go, href } from "@/lib/router"
import { Checks } from "./checks"
import { Content } from "./content"
import { Trials } from "./trials"
import { Versions } from "./versions"
import { Where } from "./where"

const TABS = [
  { id: "o-dau", label: "Đang ở đâu" },
  { id: "ban", label: "Các bản" },
  { id: "noi-dung", label: "Nội dung" },
  { id: "thu", label: "Thử" },
  { id: "kiem-tra", label: "Kiểm tra" },
]

export function SkillView({ name, tab }: { name: string; tab?: string }) {
  const skill = useCore("skill", { name })
  const deploy = useDeploy()
  const adopt = useAct("adopt", () => toast.success(`Đã ghi nhận ${name}`))
  if (skill.error) return <div className="p-6 lg:p-10"><Problem error={skill.error} retry={() => skill.refetch()} /></div>
  const s = skill.data
  if (!s) return <div className="p-6 lg:p-10"><Skeleton className="h-28" /><Skeleton className="mt-8 h-64" /></div>
  const { row } = s
  const kept = row.releases > 0
  const current = TABS.some((t) => t.id === tab) ? (tab as string) : (TABS[0]?.id as string)
  return (
    <div className="mx-auto w-full max-w-[60rem] px-4 pt-4 pb-16 sm:px-8 lg:pt-10">
      <a href={href("kho")} className="mb-4 inline-flex min-h-11 items-center gap-1.5 text-sm font-medium lg:hidden">
        <ArrowLeftIcon aria-hidden className="size-4" /> Kho skill
      </a>
      <header className="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-x-4 gap-y-4 sm:flex sm:items-start sm:gap-6">
        <TurningMask digest={row.latest?.digest ?? row.variants[0]?.digest} bare={!kept} size={112} className="self-start max-sm:[&_canvas]:h-20! max-sm:[&_canvas]:w-auto!" />
        <h1 className="title text-[1.5rem] break-words sm:hidden">{row.name}</h1>
        <div className="col-span-2 min-w-0 flex-1">
          <h1 className="title mb-2 hidden text-[1.875rem] break-words sm:block">{row.name}</h1>
          <p className="line-clamp-3 max-w-[64ch] text-pretty text-[0.9375rem] leading-relaxed text-muted-foreground">{row.description || "Skill này không có mô tả, nên ADE không biết khi nào nên dùng."}</p>
          <div className="mt-3.5 flex flex-wrap items-center gap-x-5 gap-y-2">
            {row.flags.filter((f) => f !== "untracked" || !row.plugin).map((f) => <State key={f} tone={FLAG[f].tone}>{FLAG[f].label}</State>)}
            {row.risk && <State tone={RISK[row.risk].tone}>{RISK[row.risk].label}</State>}
            <span className="text-[0.8125rem] text-muted-foreground">{num(row.descriptionTokens)} token mỗi phiên, thêm {num(row.bodyTokens)} khi được gọi</span>
          </div>
        </div>
        {!row.plugin && (
          <div className="col-span-2 flex shrink-0 gap-2">
            {row.flags.includes("untracked") ? (
              <Button size="lg" disabled={adopt.isPending} onClick={() => adopt.mutate({ skills: [name] })}>Ghi nhận</Button>
            ) : (
              <Button size="lg" disabled={!row.latest} onClick={() => deploy({ skill: name })}>Triển khai</Button>
            )}
          </div>
        )}
      </header>
      {row.plugin && <p className="mt-6 rounded-lg bg-muted px-4 py-3 text-sm leading-relaxed">Skill này do plugin {row.plugin} quản lý. Maski chỉ đọc, không ghi vào đây.</p>}
      {row.variants.length > 1 && !kept && (
        <div className="mt-6 flex flex-wrap items-center gap-4 rounded-lg bg-muted px-4 py-3 text-sm">
          <MaskRow items={row.variants} size={36} />
          <span>{row.variants.length} nội dung khác nhau cùng mang tên này.</span>
        </div>
      )}
      <Tabs value={current} onValueChange={(v) => go("kho", name, v as string)} className="mt-8 gap-6">
        <div className="-mx-4 overflow-x-auto border-b px-4 [scrollbar-width:none] sm:mx-0 sm:px-0">
          <TabsList variant="line" className="h-10! gap-3.5 sm:gap-6">
            {TABS.map((t) => (
              <TabsTrigger key={t.id} value={t.id} className="flex-none px-0 text-[0.8125rem] sm:text-sm">
                {t.label}
                {t.id === "ban" && row.releases > 0 && <span className="text-xs tabular-nums text-muted-foreground">{row.releases}</span>}
              </TabsTrigger>
            ))}
          </TabsList>
        </div>
        <TabsContent value="o-dau"><Where skill={s} /></TabsContent>
        <TabsContent value="ban"><Versions skill={s} /></TabsContent>
        <TabsContent value="noi-dung"><Content skill={s} /></TabsContent>
        <TabsContent value="thu"><Trials skill={s} /></TabsContent>
        <TabsContent value="kiem-tra"><Checks skill={s} /></TabsContent>
      </Tabs>
    </div>
  )
}
