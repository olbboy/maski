import type { LucideIcon } from "lucide-react"
import { useMemo, useState } from "react"
import { Mask } from "@/components/mask"
import { Command, CommandDialog, CommandEmpty, CommandGroup, CommandInput, CommandItem, CommandList } from "@/components/ui/command"
import { plain } from "@/lib/format"
import { useCore } from "@/lib/queries"
import { go } from "@/lib/router"

type Props = { open: boolean; onOpenChange: (o: boolean) => void; pages: readonly { id: string; label: string; icon: LucideIcon }[] }

export function CommandPalette({ open, onOpenChange, pages }: Props) {
  const [text, setText] = useState("")
  const skills = useCore("skills", {}, { enabled: open })
  const query = plain(text.trim())
  // Matching here instead of in cmdk keeps hundreds of rows out of the DOM.
  const found = useMemo(() => {
    const all = skills.data ?? []
    if (!query) return all.filter((s) => s.releases > 0).slice(0, 6)
    const by = (s: string) => plain(s).includes(query)
    const names = all.filter((s) => by(s.name))
    names.sort((a, b) => Number(plain(b.name).startsWith(query)) - Number(plain(a.name).startsWith(query)))
    return [...names, ...all.filter((s) => !by(s.name) && by(s.description))].slice(0, 12)
  }, [skills.data, query])
  const open_ = (...to: string[]) => {
    onOpenChange(false)
    setText("")
    go(...to)
  }
  const matching = pages.filter((p) => plain(p.label).includes(query))
  return (
    <CommandDialog open={open} onOpenChange={onOpenChange} title="Tìm nhanh" description="Mở một skill hoặc một màn">
      <Command shouldFilter={false}>
        <CommandInput value={text} onValueChange={setText} placeholder="Tên skill, hoặc tên màn" />
        <CommandList>
          <CommandEmpty>Không có gì khớp với “{text}”.</CommandEmpty>
          {found.length > 0 && (
            <CommandGroup heading="Skill">
              {found.map((s) => (
                <CommandItem key={s.name} value={`skill:${s.name}`} onSelect={() => open_("kho", s.name)}>
                  <Mask digest={s.latest?.digest ?? s.variants[0]?.digest} bare={!s.releases} size={22} />
                  <span className="shrink-0 font-medium">{s.name}</span>
                  <span className="truncate text-xs text-muted-foreground">{s.description}</span>
                </CommandItem>
              ))}
            </CommandGroup>
          )}
          {matching.length > 0 && (
            <CommandGroup heading="Màn">
              {matching.map((p) => (
                <CommandItem key={p.id} value={`page:${p.id}`} onSelect={() => open_(p.id)}>
                  <p.icon aria-hidden /> {p.label}
                </CommandItem>
              ))}
            </CommandGroup>
          )}
        </CommandList>
      </Command>
    </CommandDialog>
  )
}
