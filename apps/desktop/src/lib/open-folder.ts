import { toast } from "sonner"
import { inApp, reveal } from "./core"

/** What the button does depends on where Maski runs: a browser cannot open folders. */
export const openLabel = (app: string, browser: string) => (inApp ? app : browser)

export const openFolder = (path: string) =>
  reveal(path).then(
    () => inApp || toast("Đã chép đường dẫn"),
    () => toast.error("Không mở được thư mục", { description: path }),
  )
