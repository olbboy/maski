import { useState } from "react"
import { toast } from "sonner"
import type { RemoteListing } from "@/bindings/RemoteListing"
import { CandidateReview } from "@/components/candidate-review"
import { Mask } from "@/components/mask"
import { Nothing, Page, Problem, Section, State } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { codeText } from "@/lib/copy"
import { num, plain, when } from "@/lib/format"
import { useAct, useCore } from "@/lib/queries"
import { isWaiting } from "@/lib/releases"
import { href } from "@/lib/router"

export default function UpdatesPage() {
  const overview = useCore("overview")
  const sources = useCore("sources")
  const [adding, setAdding] = useState(false)
  const check = useAct("source.check", (r) => {
    const fresh = r.filter((x) => x.state === "new").length
    const failed = r.filter((x) => x.state === "failed").length
    const tail = failed ? `, ${failed} nguồn không hỏi được` : ""
    fresh ? toast.success(`${fresh} skill có bản mới${tail}`) : toast(`Không có gì mới${tail}`)
  })
  const waiting = overview.data?.attention.find((g) => g.flag === "candidate")?.entries ?? []
  const list = sources.data ?? []
  return (
    <Page
      title={!overview.data ? "Cập nhật" : waiting.length ? `${num(waiting.length)} bản mới chờ bạn xem` : "Không có bản mới nào đang chờ"}
      lead="Bản mới từ kho nguồn luôn dừng ở đây. Chưa đọc và chưa nhận thì không triển khai được."
      actions={
        <>
          <Button size="lg" variant="outline" disabled={list.length === 0 || check.isPending} onClick={() => check.mutate({})}>{check.isPending ? "Đang hỏi các kho" : "Kiểm tra bản mới"}</Button>
          <Button size="lg" onClick={() => setAdding(true)}>Thêm từ Git</Button>
        </>
      }
    >
      {(overview.error || sources.error) && <div className="mt-8"><Problem error={(overview.error ?? sources.error) as never} /></div>}
      <div className="mt-10 flex flex-col gap-12">
        {waiting.map((w) => <Waiting key={w.skill} name={w.skill} />)}
        <Section title="Kho nguồn đang theo dõi" note="Maski chỉ hỏi khi bạn bấm Kiểm tra bản mới.">
          {sources.data && list.length === 0 ? (
            <Nothing title="Chưa theo dõi kho nào" action={<Button variant="outline" onClick={() => setAdding(true)}>Thêm từ Git</Button>}>
              Dán địa chỉ một kho GitHub để chọn skill. Khi ghi nhận skill cài bằng npx skills, Maski cũng tự nhớ nguồn của nó.
            </Nothing>
          ) : (
            <ul>{list.map((s) => <SourceLine key={s.skill} source={s} />)}</ul>
          )}
        </Section>
      </div>
      {adding && <Add close={() => setAdding(false)} />}
    </Page>
  )
}

function SourceLine({ source: s }: { source: import("@/bindings/Source").Source }) {
  const forget = useAct("source.delete", () => toast("Đã thôi theo dõi. Các bản đã lấy vẫn còn trong kho."))
  return (
    <li className="flex flex-wrap items-center gap-x-4 gap-y-1 border-t py-3">
      <span className="min-w-0 flex-1 basis-56">
        <a href={href("kho", s.skill)} className="text-sm font-medium underline-offset-4 hover:underline">{s.skill}</a>
        <span className="block truncate text-[0.8125rem] text-muted-foreground">{s.url.replace("https://github.com/", "")}{s.subdir && `/${s.subdir}`}{s.reference && `, nhánh ${s.reference}`}</span>
      </span>
      {s.error ? <State tone="bad">{codeText(s.error)}</State> : <span className="text-[0.8125rem] text-muted-foreground">{s.checkedAt ? `Đã hỏi ${when(s.checkedAt)}` : "Chưa hỏi lần nào"}</span>}
      <Button size="sm" variant="ghost" onClick={() => forget.mutate({ skill: s.skill })}>Thôi theo dõi</Button>
    </li>
  )
}

function Waiting({ name }: { name: string }) {
  const skill = useCore("skill", { name })
  const s = skill.data
  if (!s) return null
  const candidates = s.releases.filter((r) => isWaiting(r, s.releases))
  return candidates.map((r) => (
    <article key={r.id}>
      <header className="flex items-center gap-4">
        <Mask digest={r.digest} size={48} />
        <div className="min-w-0">
          <h2 className="text-[1.0625rem] font-semibold"><a href={href("kho", name)} className="underline-offset-4 hover:underline">{name}</a> <span className="font-normal text-muted-foreground">v{r.seq}</span></h2>
          <p className="text-[0.8125rem] break-words whitespace-pre-line text-muted-foreground">{r.note || `Từ ${r.origin.url?.replace("https://github.com/", "") ?? "nguồn"}`}</p>
        </div>
      </header>
      <CandidateReview release={r} skill={s} />
    </article>
  ))
}

function Add({ close }: { close: () => void }) {
  const [url, setUrl] = useState("")
  const [reference, setReference] = useState("")
  const [found, setFound] = useState<RemoteListing | null>(null)
  const [picked, setPicked] = useState<string[]>([])
  const [text, setText] = useState("")
  const browse = useAct("source.browse", (l) => {
    setFound(l)
    setText("")
    setPicked(l.skills.length === 1 ? [l.skills[0]?.subdir ?? ""] : [])
  })
  const take = useAct("source.import", (r) => {
    const fresh = r.filter((x) => x.status === "candidate").length
    fresh ? toast.success(`Đã lấy ${fresh} skill, đang chờ bạn xem`) : toast("Nội dung này đã có sẵn trong kho")
    close()
  })
  const q = plain(text.trim())
  const shown = found?.skills.filter((s) => !q || plain(`${s.name} ${s.description}`).includes(q)) ?? []
  return (
    <Dialog open onOpenChange={(o) => !o && close()}>
      <DialogContent className="flex max-h-[88dvh] flex-col sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle className="title text-lg">Thêm skill từ Git</DialogTitle>
          <DialogDescription>Maski đọc nội dung trong kho mà không chạy gì từ đó.</DialogDescription>
        </DialogHeader>
        <form className="grid gap-4 sm:grid-cols-[minmax(0,1fr)_11rem_auto] sm:items-start" onSubmit={(e) => { e.preventDefault(); browse.mutate({ url, reference: reference.trim() || null }) }}>
          <Field>
            <FieldLabel htmlFor="git-url">Địa chỉ</FieldLabel>
            <Input id="git-url" autoFocus autoComplete="off" spellCheck={false} value={url} onChange={(e) => setUrl(e.target.value)} placeholder="owner/repo" />
            <FieldDescription>Dán cả đường dẫn tới một thư mục trên GitHub cũng được.</FieldDescription>
          </Field>
          <Field>
            <FieldLabel htmlFor="git-ref">Nhánh hoặc thẻ</FieldLabel>
            <Input id="git-ref" autoComplete="off" spellCheck={false} value={reference} onChange={(e) => setReference(e.target.value)} placeholder="Mặc định" />
          </Field>
          <Button type="submit" variant={found ? "outline" : "default"} disabled={!url.trim() || browse.isPending} className="sm:mt-6.5">{browse.isPending ? "Đang đọc kho" : "Xem kho"}</Button>
        </form>
        {found && (
          <>
            <div className="flex items-center justify-between gap-4">
              <p className="text-sm font-medium">{found.skills.length ? `${num(found.skills.length)} skill trong kho` : "Kho này không có file SKILL.md nào"}</p>
              {found.skills.length > 8 && <Input aria-label="Lọc skill trong kho" className="max-w-48" placeholder="Lọc" value={text} onChange={(e) => setText(e.target.value)} />}
            </div>
            <ul className="scroll-quiet min-h-0 flex-1 overflow-y-auto">
              {shown.map((s) => (
                <li key={s.subdir} className="border-t">
                  <label className="flex cursor-pointer items-start gap-3 py-2.5">
                    <Checkbox className="mt-0.5" checked={picked.includes(s.subdir)} onCheckedChange={(on) => setPicked((p) => (on ? [...p, s.subdir] : p.filter((x) => x !== s.subdir)))} />
                    <span className="min-w-0 flex-1">
                      <span className="text-sm font-medium">{s.name}</span>
                      {s.known && <span className="ml-2 text-xs text-muted-foreground">đã có trong kho, sẽ thêm thành bản mới</span>}
                      <span className="line-clamp-2 text-[0.8125rem] leading-relaxed text-muted-foreground">{s.description}</span>
                    </span>
                  </label>
                </li>
              ))}
            </ul>
          </>
        )}
        <DialogFooter>
          <Button variant="ghost" onClick={close}>Đóng</Button>
          <Button disabled={!found || picked.length === 0 || take.isPending} onClick={() => found && take.mutate({ url: found.url, reference: found.reference, subdirs: picked })}>{take.isPending ? "Đang lấy" : `Lấy ${picked.length || ""} skill`}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
