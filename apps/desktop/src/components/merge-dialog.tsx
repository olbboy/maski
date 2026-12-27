import { useState } from "react"
import { toast } from "sonner"
import type { MergeFile } from "@/bindings/MergeFile"
import type { Release } from "@/bindings/Release"
import type { Resolution } from "@/bindings/Resolution"
import { Mask } from "@/components/mask"
import { Problem, State } from "@/components/page"
import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Textarea } from "@/components/ui/textarea"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { useAct, useCore } from "@/lib/queries"
import { releaseName } from "@/lib/releases"

const STATE = {
  mine: "Chỉ bạn sửa",
  theirs: "Chỉ nguồn sửa",
  combined: "Cả hai sửa, ghép được",
  conflict: "Cả hai sửa cùng chỗ",
}
type Side = "mine" | "theirs" | "text"
const START: Record<MergeFile["state"], Side | ""> = { mine: "mine", theirs: "theirs", combined: "text", conflict: "" }

export function MergeDialog({ mine, theirs, close }: { mine: Release; theirs: Release; close: () => void }) {
  const preview = useCore("merge.preview", { mine: mine.id, theirs: theirs.id })
  const [sides, setSides] = useState<Record<string, Side>>({})
  const [texts, setTexts] = useState<Record<string, string>>({})
  const save = useAct("merge.save", (r) => {
    // Taking one side for every file gives back that very version.
    if (r.id === theirs.id) toast.success("Đã nhận nguyên bản của nguồn", { description: "Phần bạn sửa vẫn còn ở bản cũ." })
    else if (r.id === mine.id) toast("Giữ nguyên bản của bạn", { description: "Bản từ nguồn đã được từ chối." })
    else toast.success(`Đã tạo bản ${releaseName(r)}`, { description: "Chưa triển khai ở đâu. Thử trước rồi hãy đặt vào ADE." })
    close()
  })
  const files = preview.data?.files ?? []
  const side = (f: MergeFile) => sides[f.path] ?? START[f.state]
  const text = (f: MergeFile) => texts[f.path] ?? f.text ?? ""
  const marked = (f: MergeFile) => side(f) === "text" && /^(<{7}|>{7}) /m.test(text(f))
  const left = files.filter((f) => !side(f) || marked(f)).length
  const resolutions = (): Record<string, Resolution> =>
    Object.fromEntries(files.map((f) => [f.path, side(f) === "text" ? { text: text(f) } : (side(f) as "mine" | "theirs")]))
  return (
    <Dialog open onOpenChange={(o) => !o && close()}>
      <DialogContent className="flex max-h-[90dvh] flex-col sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle className="title text-lg">Trộn hai bản của {mine.skill}</DialogTitle>
          <DialogDescription>Kết quả là một bản mới. Hai bản gốc vẫn còn nguyên.</DialogDescription>
        </DialogHeader>
        <div className="flex flex-wrap items-center gap-x-6 gap-y-2 text-sm">
          <span className="flex items-center gap-2"><Mask digest={mine.digest} size={34} /> Của bạn, {releaseName(mine)}</span>
          <span className="flex items-center gap-2"><Mask digest={theirs.digest} size={34} /> Của nguồn, {releaseName(theirs)}</span>
        </div>
        {preview.error && <Problem error={preview.error} />}
        <ul className="scroll-quiet min-h-0 flex-1 overflow-y-auto pr-1">
          {files.map((f) => (
            <li key={f.path} className="border-t py-3">
              <div className="flex flex-wrap items-center gap-3">
                <span className="min-w-0 flex-1 basis-40">
                  <span className="block truncate font-mono text-[0.8125rem]">{f.path}</span>
                  <State tone={f.state === "conflict" ? "warn" : "quiet"}>{STATE[f.state]}</State>
                </span>
                <ToggleGroup variant="outline" size="sm" aria-label={`Chọn nội dung cho ${f.path}`} value={side(f) ? [side(f)] : []} onValueChange={(v) => v[0] && setSides((s) => ({ ...s, [f.path]: v[0] as Side }))}>
                  <ToggleGroupItem value="mine">{f.mineRemoved ? "Bỏ file" : "Của bạn"}</ToggleGroupItem>
                  {f.text !== null && <ToggleGroupItem value="text">Ghép</ToggleGroupItem>}
                  <ToggleGroupItem value="theirs">{f.theirsRemoved ? "Bỏ file" : "Của nguồn"}</ToggleGroupItem>
                </ToggleGroup>
              </div>
              {side(f) === "text" && (
                <Textarea aria-label={`Nội dung ghép của ${f.path}`} aria-invalid={marked(f)} spellCheck={false} rows={12} className="mt-3 max-h-80 font-mono text-xs leading-5" value={text(f)} onChange={(e) => setTexts((t) => ({ ...t, [f.path]: e.target.value }))} />
              )}
              {marked(f) && <p className="mt-1.5 text-[0.8125rem] text-warn">Xoá các dòng dấu xung đột sau khi chọn nội dung.</p>}
            </li>
          ))}
        </ul>
        <DialogFooter className="sm:items-center">
          {left > 0 && <span className="order-last text-sm sm:order-first sm:mr-auto text-muted-foreground">Còn {left} file cần chọn</span>}
          <Button variant="ghost" onClick={close}>Đóng</Button>
          <Button disabled={!preview.data || left > 0 || save.isPending} onClick={() => save.mutate({ mine: mine.id, theirs: theirs.id, resolutions: resolutions(), note: "" })}>Tạo bản trộn</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
