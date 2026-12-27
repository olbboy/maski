import { useState } from "react"
import { toast } from "sonner"
import type { Deployment } from "@/bindings/Deployment"
import { Swap } from "@/components/deployment-line"
import { Nothing, Page, Problem, State } from "@/components/page"
import { AlertDialog, AlertDialogAction, AlertDialogCancel, AlertDialogContent, AlertDialogDescription, AlertDialogFooter, AlertDialogHeader, AlertDialogTitle } from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import { Skeleton } from "@/components/ui/skeleton"
import { agentName } from "@/lib/copy"
import { tilde, when } from "@/lib/format"
import { openFolder, openLabel } from "@/lib/open-folder"
import { useAct, useCore } from "@/lib/queries"
import { href } from "@/lib/router"

export default function HistoryPage() {
  const history = useCore("history")
  const [undo, setUndo] = useState<Deployment | null>(null)
  const rollback = useAct("rollback", () => {
    setUndo(null)
    toast.success("Đã quay lui, thư mục trở về như trước")
  })
  const list = history.data
  return (
    <Page title="Lịch sử" lead="Mỗi lần triển khai đều giữ lại nội dung trước đó. Quay lui là đặt đúng nội dung ấy về chỗ cũ.">
      <div className="mt-10">
        {history.error && <Problem error={history.error} retry={() => history.refetch()} />}
        {!list && !history.error && <Skeleton className="h-64" />}
        {list?.length === 0 && <Nothing title="Chưa có lần triển khai nào" action={<Button variant="outline" nativeButton={false} render={<a href={href("kho")} />}>Mở Kho skill</Button>}>Mở một skill, chọn bản và nơi đặt. Lần đó sẽ hiện ở đây kèm nút quay lui.</Nothing>}
        <ol>{list?.map((d) => <Entry key={d.id} deployment={d} all={list} onUndo={() => setUndo(d)} />)}</ol>
      </div>
      <AlertDialog open={!!undo} onOpenChange={(o) => !o && setUndo(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Quay lui {undo?.items.length === 1 ? "nơi này" : `cả ${undo?.items.length} nơi`}?</AlertDialogTitle>
            <AlertDialogDescription>Thư mục trở về đúng như trước lần triển khai. Nếu ai đó đã sửa tay sau đó, Maski dừng lại chứ không ghi đè. Các nơi này sẽ không tự nhận bản mới cho tới khi bạn cho phép.</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Để nguyên</AlertDialogCancel>
            <AlertDialogAction disabled={rollback.isPending} onClick={() => undo && rollback.mutate({ id: undo.id })}>Quay lui</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </Page>
  )
}

function Entry({ deployment: d, all, onUndo }: { deployment: Deployment; all: Deployment[]; onUndo: () => void }) {
  const about = useCore("about")
  const names = [...new Set(d.items.map((i) => i.change.skill))]
  const undone = all.find((x) => x.id === d.undoes)
  const title = names.length === 1 ? names[0] : `${names.length} skill`
  return (
    <li className="border-t py-5">
      <div className="flex flex-wrap items-start justify-between gap-x-6 gap-y-3">
        <div className="min-w-0">
          <h2 className="text-base font-semibold break-words">{undone ? `Quay lui ${title}` : title}</h2>
          <p className="mt-0.5 text-[0.8125rem] text-muted-foreground">{when(d.createdAt)}, {d.items.length} nơi{undone && `, trả lại lần ${when(undone.createdAt)}`}</p>
          {d.reason && <p className="mt-1.5 max-w-[60ch] text-sm leading-relaxed">Lý do: {d.reason}</p>}
        </div>
        {d.undoneBy ? <State tone="quiet">Đã quay lui</State> : d.state === "needsAttention" ? <State tone="bad">Bị ngắt giữa chừng</State> : d.state === "reversed" ? <State tone="quiet">Đã tự trả lại vì lỗi</State> : d.state === "settled" ? <State tone="quiet">Đã xử lý tay</State> : d.state === "running" ? <State tone="quiet">Đang ghi</State> : <Button variant="outline" size="sm" onClick={onUndo}>Quay lui</Button>}
      </div>
      {d.state === "needsAttention" && <Stuck deployment={d} home={about.data?.home} />}
      <ul className="mt-3 grid gap-x-10 md:grid-cols-2">
        {d.items.map((i) => (
          <li key={i.path} className="flex min-w-0 items-center gap-3 py-1.5">
            <Swap before={i.before.digest} after={i.after.digest} size={30} />
            <span className="min-w-0 flex-1">
              <span className="block truncate text-sm">{names.length > 1 && <span className="font-medium">{i.change.skill} </span>}{agentName(i.change.agent)}</span>
              <span className="block truncate font-mono text-xs text-muted-foreground" title={i.path}>{tilde(i.path, about.data?.home)}</span>
            </span>
          </li>
        ))}
      </ul>
      {d.state === "reversed" && d.items.filter((i) => i.after.keptAt).map((i) => <SetAside key={i.path} path={i.path} keptAt={i.after.keptAt as string} home={about.data?.home} />)}
    </li>
  )
}

/** Work found in a folder when it was put back. Without this line nobody would know it still exists. */
function SetAside({ path, keptAt, home }: { path: string; keptAt: string; home?: string }) {
  return (
    <div className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2 rounded-lg border bg-card p-4">
      <p className="min-w-0 flex-1 basis-64 text-sm leading-relaxed">
        Thư mục này đã có thay đổi trước khi được trả lại. Maski cất riêng bản đó.
        <span className="mt-1 block font-mono text-xs break-all text-muted-foreground">{tilde(path, home)}</span>
      </p>
      <Button size="sm" variant="outline" onClick={() => openFolder(keptAt)}>{openLabel("Mở bản đã cất", "Chép nơi cất")}</Button>
    </div>
  )
}

/** Something was in the way when Maski tried to put the old content back. Says where both copies are. */
function Stuck({ deployment: d, home }: { deployment: Deployment; home?: string }) {
  const retry = useAct("deploy.retryRestore", () => toast.success("Đã trả các thư mục về như trước"))
  const settle = useAct("deploy.settle", () => toast("Đã đánh dấu xử lý xong. Không file nào bị đụng tới."))
  const busy = retry.isPending || settle.isPending
  return (
    <div className="mt-4 rounded-lg border border-bad/40 bg-card p-4">
      <p className="max-w-[64ch] text-sm leading-relaxed">Maski không trả lại được nội dung cũ vì thư mục đã bị thay đổi bởi chương trình khác. Bản cũ vẫn còn nguyên ở nơi cất tạm. Dời hoặc xoá thư mục đang vướng rồi bấm Thử trả lại.</p>
      <ul className="mt-3">
        {d.items.map((i) => (
          <li key={i.path} className="flex flex-wrap items-center gap-x-4 gap-y-2 border-t py-2.5">
            <span className="min-w-0 flex-1 basis-64 font-mono text-xs leading-relaxed break-all">
              <span className="block"><span className="font-sans font-medium">Đang vướng: </span>{tilde(i.path, home)}</span>
              <span className="mt-1 block text-muted-foreground"><span className="font-sans font-medium">Bản cũ cất ở: </span>{tilde(i.scratch, home)}</span>
            </span>
            <span className="flex flex-wrap gap-1.5">
              <Button size="sm" variant="outline" onClick={() => openFolder(i.path)}>{openLabel("Mở thư mục", "Chép đường dẫn")}</Button>
              <Button size="sm" variant="outline" onClick={() => openFolder(i.scratch)}>{openLabel("Mở nơi cất tạm", "Chép nơi cất tạm")}</Button>
            </span>
          </li>
        ))}
      </ul>
      <div className="mt-3 flex flex-wrap gap-2">
        <Button size="sm" disabled={busy} onClick={() => retry.mutate({ id: d.id })}>Thử trả lại</Button>
        <Button size="sm" variant="ghost" disabled={busy} onClick={() => settle.mutate({ id: d.id })}>Tôi đã tự xử lý xong</Button>
      </div>
    </div>
  )
}
