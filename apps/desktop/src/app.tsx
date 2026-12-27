import { lazy, Suspense } from "react"
import { AppShell } from "@/components/app-shell"
import { DeployProvider } from "@/components/deploy-sheet"
import { MaskDefs } from "@/components/mask"
import { Toaster } from "@/components/ui/sonner"
import { TooltipProvider } from "@/components/ui/tooltip"
import { useRoute } from "@/lib/router"
import { OverviewPage } from "@/pages/overview"

const LibraryPage = lazy(() => import("@/pages/library"))
const BoardPage = lazy(() => import("@/pages/board"))
const UpdatesPage = lazy(() => import("@/pages/updates"))
const AuditPage = lazy(() => import("@/pages/audit"))
const HistoryPage = lazy(() => import("@/pages/history"))
const SettingsPage = lazy(() => import("@/pages/settings"))

function Screen() {
  const [page, ...rest] = useRoute()
  switch (page) {
    case "kho":
      return <LibraryPage skill={rest[0]} tab={rest[1]} />
    case "ma-tran":
      return <BoardPage scope={rest[0]} />
    case "cap-nhat":
      return <UpdatesPage />
    case "kiem-tra":
      return <AuditPage />
    case "lich-su":
      return <HistoryPage />
    case "cai-dat":
      return <SettingsPage />
    default:
      return <OverviewPage />
  }
}

export function App() {
  return (
    <TooltipProvider delay={350}>
      <MaskDefs />
      <DeployProvider>
        <AppShell>
          <Suspense fallback={null}>
            <Screen />
          </Suspense>
        </AppShell>
      </DeployProvider>
      {/* Clear of page actions, sheet buttons and the tab bar on phones. */}
      <Toaster position="top-center" />
    </TooltipProvider>
  )
}
