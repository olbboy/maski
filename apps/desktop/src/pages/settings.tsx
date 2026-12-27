import { FolderPlusIcon, XIcon } from "lucide-react"
import { useEffect, useState } from "react"
import { toast } from "sonner"
import type { LockImport } from "@/bindings/LockImport"
import type { Project } from "@/bindings/Project"
import type { Settings } from "@/bindings/Settings"
import type { SkillSet } from "@/bindings/SkillSet"
import { useDeploy } from "@/components/deploy-sheet"
import { Nothing, Page, Problem, Section, State } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Field, FieldError, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { agentName } from "@/lib/copy"
import { pickFolder } from "@/lib/core"
import { plain, tilde } from "@/lib/format"
import { openFolder, openLabel } from "@/lib/open-folder"
import { useAct, useAgents, useCore } from "@/lib/queries"
import { type Theme, useTheme } from "@/lib/theme"

export default function SettingsPage() {
  const settings = useCore("settings")
  const agents = useCore("agents")
  const about = useCore("about")
  const save = useAct("settings.save")
  const [theme, setTheme] = useTheme()
  const s = settings.data
  // Each save sends every setting, so a second one has to wait for the first.
  const set = (part: Partial<Settings>) => s && save.mutate({ ...s, ...part })
  return (
    <Page title="Cài đặt">
      {settings.error && <div className="mt-8"><Problem error={settings.error} /></div>}
      <div className="mt-10 flex max-w-[48rem] flex-col gap-14">
        <Section title="Giao diện">
          <ToggleGroup variant="outline" aria-label="Nền" value={[theme]} onValueChange={(v) => v[0] && setTheme(v[0] as Theme)}>
            <ToggleGroupItem value="system" className="px-4">Theo máy</ToggleGroupItem>
            <ToggleGroupItem value="light" className="px-4">Sáng</ToggleGroupItem>
            <ToggleGroupItem value="dark" className="px-4">Tối</ToggleGroupItem>
          </ToggleGroup>
        </Section>
        {s && (
          <Section title="Khi triển khai">
            <Toggle title="Hỏi lý do khi bản chưa được thử" note="Triển khai một bản chưa có kết quả đạt trên ADE đó thì phải ghi lý do. Bản từng thử không đạt thì luôn phải ghi." on={s.gate === "strict"} disabled={save.isPending} change={(on) => set({ gate: on ? "strict" : "relaxed" })} />
            <Toggle title="Đọc nhật ký để đếm số lần gọi skill" note="Đọc nhật ký phiên của Claude Code ngay trên máy, chỉ đếm tên skill. Không gửi đi đâu và không lưu nội dung." on={s.readUsage} disabled={save.isPending} change={(on) => set({ readUsage: on })} />
          </Section>
        )}
        <Projects home={about.data?.home} />
        <Sets />
        {s && (
          <Section title="ADE hiện trong Maski" note="Bỏ chọn để ẩn khỏi bảng và các phép kiểm. Skill của ADE đó vẫn nguyên.">
            <ul className="grid sm:grid-cols-2 sm:gap-x-10">
              {agents.data?.filter((a) => a.id !== "shared").map((a) => (
                <li key={a.id}>
                  <label className="flex min-h-12 cursor-pointer items-center gap-3 border-t py-2 text-sm">
                    <Checkbox disabled={save.isPending} checked={!s.hiddenAgents.includes(a.id)} onCheckedChange={(on) => set({ hiddenAgents: on ? s.hiddenAgents.filter((x) => x !== a.id) : [...s.hiddenAgents, a.id] })} />
                    <span className="flex-1 font-medium">{agentName(a.id)}</span>
                    <span className="text-[0.8125rem] text-muted-foreground">{a.present ? tilde(a.globalDir, about.data?.home) : "Chưa thấy trên máy"}</span>
                  </label>
                </li>
              ))}
            </ul>
          </Section>
        )}
        {about.data && (
          <Section title="Về Maski">
            <p className="text-sm leading-relaxed text-muted-foreground">Phiên bản {about.data.version}. Kho bản và lịch sử nằm ở <span className="font-mono text-xs break-all text-foreground">{tilde(about.data.data, about.data.home)}</span></p>
            <Button variant="outline" size="sm" className="mt-3" onClick={() => openFolder(about.data.data)}>{openLabel("Mở thư mục dữ liệu", "Chép đường dẫn")}</Button>
          </Section>
        )}
      </div>
    </Page>
  )
}

function Toggle({ title, note, on, disabled, change }: { title: string; note: string; on: boolean; disabled: boolean; change: (on: boolean) => void }) {
  return (
    <label className="flex cursor-pointer items-start justify-between gap-6 border-t py-4">
      <span className="min-w-0">
        <span className="block text-sm font-medium">{title}</span>
        <span className="mt-0.5 block max-w-[58ch] text-[0.8125rem] leading-relaxed text-muted-foreground">{note}</span>
      </span>
      <Switch checked={on} disabled={disabled} onCheckedChange={change} className="mt-0.5" />
    </label>
  )
}

function Projects({ home }: { home?: string }) {
  const projects = useCore("projects")
  const suggest = useCore("projects.suggest")
  const add = useAct("project.add", (p) => toast.success(`Đã thêm dự án ${p.name}`))
  const [lock, setLock] = useState<{ project: Project; result: LockImport } | null>(null)
  const ideas = (suggest.data ?? []).slice(0, 6)
  return (
    <Section
      title="Dự án"
      note="Dự án có thể dùng bản skill riêng, khác với bản toàn máy."
      action={<Button variant="outline" size="sm" onClick={async () => { const path = await pickFolder("Chọn thư mục dự án"); if (path) add.mutate({ path }) }}><FolderPlusIcon aria-hidden /> Thêm</Button>}
    >
      {projects.data?.length === 0 && <Nothing title="Chưa theo dõi dự án nào">Thêm một thư mục dự án để đặt bản skill riêng cho nó, và để ghi tệp khoá phiên bản dùng chung với người khác.</Nothing>}
      <ul>{projects.data?.map((p) => <ProjectLine key={p.id} project={p} home={home} onImport={(result) => setLock({ project: p, result })} />)}</ul>
      {ideas.length > 0 && (
        <div className="mt-5">
          <p className="mb-2 text-[0.8125rem] text-muted-foreground">Có skill bên trong nhưng chưa theo dõi:</p>
          <div className="flex flex-wrap gap-2">{ideas.map((p) => <Button key={p} variant="outline" size="sm" className="max-w-full" title={p} onClick={() => add.mutate({ path: p })}><FolderPlusIcon aria-hidden /><span className="truncate">{tilde(p, home)}</span></Button>)}</div>
        </div>
      )}
      {lock && <LockResult {...lock} close={() => setLock(null)} />}
    </Section>
  )
}

function ProjectLine({ project: p, home, onImport }: { project: Project; home?: string; onImport: (r: LockImport) => void }) {
  const remove = useAct("project.remove", () => toast("Đã thôi theo dõi dự án. File trong dự án vẫn nguyên."))
  const write = useAct("project.exportLock", (path) => toast.success("Đã ghi tệp khoá", { description: tilde(path, home) }))
  const read = useAct("project.importLock", onImport)
  return (
    <li className="flex flex-wrap items-center gap-x-4 gap-y-2 border-t py-3">
      <span className="min-w-0 flex-1 basis-52">
        <span className="block text-sm font-medium">{p.name}</span>
        <span className="block truncate font-mono text-xs text-muted-foreground" title={p.path}>{tilde(p.path, home)}</span>
        {!p.exists && <State tone="bad">Không còn thư mục này</State>}
      </span>
      <span className="flex gap-1.5">
        <Button size="sm" variant="ghost" disabled={!p.exists || write.isPending} onClick={() => write.mutate({ id: p.id })}>Ghi tệp khoá</Button>
        <Button size="sm" variant="ghost" disabled={!p.exists || read.isPending} onClick={() => read.mutate({ id: p.id })}>Đọc tệp khoá</Button>
        <Button size="icon-sm" variant="ghost" aria-label={`Thôi theo dõi ${p.name}`} onClick={() => remove.mutate({ id: p.id })}><XIcon /></Button>
      </span>
    </li>
  )
}

function LockResult({ project, result: r, close }: { project: Project; result: LockImport; close: () => void }) {
  const deploy = useDeploy()
  return (
    <Dialog open onOpenChange={(o) => !o && close()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle className="title text-lg">Tệp khoá của {project.name}</DialogTitle>
          <DialogDescription>Tệp khoá ghi dự án này cần đúng bản nào của từng skill.</DialogDescription>
        </DialogHeader>
        <div className="flex flex-col gap-3 text-sm leading-relaxed">
          {r.changes.length > 0 ? <p>{r.changes.length} nơi cần đổi bản cho khớp.</p> : r.missing.length === 0 && r.toReview.length === 0 && <State tone="ok">Dự án đã khớp với tệp khoá</State>}
          {r.toReview.length > 0 && <p>Vừa lấy về và đang chờ bạn xem ở màn Cập nhật: {r.toReview.join(", ")}.</p>}
          {r.missing.length > 0 && <p className="text-bad">Không tìm được đúng bản: {r.missing.map((m) => m.skill).join(", ")}. Nhờ người ghi tệp khoá gửi skill, hoặc đẩy lên Git.</p>}
        </div>
        <DialogFooter>
          <Button variant="ghost" onClick={close}>Đóng</Button>
          {r.changes.length > 0 && <Button onClick={() => { close(); deploy({ title: `Đưa ${project.name} về đúng tệp khoá`, changes: r.changes }) }}>Xem trước</Button>}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

function Sets() {
  const sets = useCore("sets")
  const [edit, setEdit] = useState<SkillSet | null>(null)
  const [place, setPlace] = useState<SkillSet | null>(null)
  const remove = useAct("set.delete")
  return (
    <Section title="Bộ skill" note="Gom các skill hay đi cùng nhau để đặt vào một dự án mới trong một lần." action={<Button variant="outline" size="sm" onClick={() => setEdit({ name: "", skills: [] })}>Tạo bộ</Button>}>
      {sets.data?.length === 0 && <Nothing title="Chưa có bộ nào">Ví dụ một bộ “Giao diện” gồm ba skill bạn luôn bật khi làm web.</Nothing>}
      <ul>
        {sets.data?.map((s) => (
          <li key={s.name} className="flex flex-wrap items-center gap-x-4 gap-y-2 border-t py-3">
            <span className="min-w-0 flex-1 basis-52"><span className="block text-sm font-medium">{s.name}</span><span className="block truncate text-[0.8125rem] text-muted-foreground">{s.skills.join(", ")}</span></span>
            <span className="flex gap-1.5">
              <Button size="sm" variant="outline" onClick={() => setPlace(s)}>Triển khai</Button>
              <Button size="sm" variant="ghost" onClick={() => setEdit(s)}>Sửa</Button>
              <Button size="icon-sm" variant="ghost" aria-label={`Xoá bộ ${s.name}`} onClick={() => remove.mutate({ name: s.name })}><XIcon /></Button>
            </span>
          </li>
        ))}
      </ul>
      {edit && <EditSet set={edit} close={() => setEdit(null)} />}
      {place && <PlaceSet set={place} close={() => setPlace(null)} />}
    </Section>
  )
}

function EditSet({ set, close }: { set: SkillSet; close: () => void }) {
  const [name, setName] = useState(set.name)
  const [picked, setPicked] = useState(set.skills)
  const [text, setText] = useState("")
  const skills = useCore("skills")
  const sets = useCore("sets")
  const taken = !set.name && !!sets.data?.some((x) => x.name === name.trim())
  const save = useAct("set.save", close)
  const rows = (skills.data ?? []).filter((s) => s.releases > 0 && !s.plugin && plain(s.name).includes(plain(text.trim())))
  rows.sort((a, b) => Number(set.skills.includes(b.name)) - Number(set.skills.includes(a.name)))
  return (
    <Dialog open onOpenChange={(o) => !o && close()}>
      <DialogContent className="flex max-h-[85dvh] flex-col">
        <DialogHeader>
          <DialogTitle className="title text-lg">{set.name ? "Sửa bộ skill" : "Tạo bộ skill"}</DialogTitle>
          <DialogDescription>Chỉ chọn được skill đã ghi nhận.</DialogDescription>
        </DialogHeader>
        <Field><FieldLabel htmlFor="set-name">Tên bộ</FieldLabel><Input id="set-name" value={name} disabled={!!set.name} onChange={(e) => setName(e.target.value)} placeholder="Ví dụ: Giao diện" aria-invalid={taken} />{taken && <FieldError>Đã có bộ mang tên này.</FieldError>}</Field>
        <Input aria-label="Lọc skill" placeholder="Lọc skill" value={text} onChange={(e) => setText(e.target.value)} />
        <ul className="scroll-quiet min-h-32 flex-1 overflow-y-auto">
          {rows.slice(0, 100).map((s) => (
            <li key={s.name}><label className="flex min-h-10 cursor-pointer items-center gap-3 border-t text-sm"><Checkbox checked={picked.includes(s.name)} onCheckedChange={(on) => setPicked((p) => (on ? [...p, s.name] : p.filter((x) => x !== s.name)))} /><span className="truncate">{s.name}</span></label></li>
          ))}
          {rows.length > 100 && <li className="border-t py-2 text-[0.8125rem] text-muted-foreground">Gõ để lọc thêm {rows.length - 100} skill nữa.</li>}
          {rows.length === 0 && <li className="py-3 text-sm text-muted-foreground">Không có skill đã ghi nhận nào khớp.</li>}
        </ul>
        <DialogFooter><Button variant="ghost" onClick={close}>Đóng</Button><Button disabled={!name.trim() || taken || picked.length === 0 || save.isPending} onClick={() => save.mutate({ name: name.trim(), skills: picked })}>{picked.length ? `Lưu bộ ${picked.length} skill` : "Lưu bộ"}</Button></DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

function PlaceSet({ set, close }: { set: SkillSet; close: () => void }) {
  const projects = useCore("projects")
  const agents = useAgents()
  const skills = useCore("skills")
  const deploy = useDeploy()
  const [scope, setScope] = useState("")
  const [picked, setPicked] = useState<string[]>([])
  const scopes = [...(projects.data ?? []).map((p) => ({ value: p.id, label: p.name })), { value: "global", label: "Toàn máy" }]
  const first = projects.data ? (projects.data[0]?.id ?? "global") : ""
  useEffect(() => {
    if (first) setScope((s) => s || first)
  }, [first])
  const latest = (name: string) => skills.data?.find((s) => s.name === name)?.latest?.id
  const known = set.skills.filter(latest)
  const changes = known.flatMap((skill) => picked.map((agent) => ({ skill, agent, scope, release: latest(skill) as string })))
  return (
    <Dialog open onOpenChange={(o) => !o && close()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle className="title min-w-0 pr-6 text-lg break-words">Đặt bộ {set.name}</DialogTitle>
          <DialogDescription>Dùng bản mới nhất của từng skill. Bước sau cho xem trước từng thư mục.</DialogDescription>
        </DialogHeader>
        <Field>
          <FieldLabel htmlFor="set-scope">Phạm vi</FieldLabel>
          <Select value={scope} onValueChange={(v) => setScope(v as string)} items={scopes}><SelectTrigger id="set-scope" className="w-full"><SelectValue /></SelectTrigger><SelectContent>{scopes.map((s) => <SelectItem key={s.value} value={s.value}>{s.label}</SelectItem>)}</SelectContent></Select>
        </Field>
        <fieldset>
          <legend className="mb-1 text-sm font-medium">ADE</legend>
          {agents?.map((a) => (
            <label key={a.id} className="flex min-h-10 cursor-pointer items-center gap-3 border-t text-sm"><Checkbox checked={picked.includes(a.id)} onCheckedChange={(on) => setPicked((p) => (on ? [...p, a.id] : p.filter((x) => x !== a.id)))} />{agentName(a.id)}</label>
          ))}
        </fieldset>
        {known.length < set.skills.length && <State tone="warn">{set.skills.length - known.length} skill trong bộ chưa có bản dùng được</State>}
        <DialogFooter><Button variant="ghost" onClick={close}>Đóng</Button><Button disabled={changes.length === 0} onClick={() => { close(); deploy({ title: `Đặt bộ ${set.name}`, changes }) }}>Xem trước</Button></DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
