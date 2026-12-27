import type { ArmState } from "@/bindings/ArmState"
import type { CellState } from "@/bindings/CellState"
import type { Finding } from "@/bindings/Finding"
import type { Flag } from "@/bindings/Flag"
import type { Lint } from "@/bindings/Lint"
import type { Notice } from "@/bindings/Notice"
import type { ReleaseStatus } from "@/bindings/ReleaseStatus"
import type { RiskLevel } from "@/bindings/RiskLevel"
import type { CoreError } from "./core"

export const AGENT: Record<string, string> = {
  claude: "Claude Code",
  codex: "Codex",
  cursor: "Cursor",
  grok: "Grok",
  gemini: "Gemini CLI",
  antigravity: "Antigravity",
  opencode: "OpenCode",
  copilot: "Copilot",
  devin: "Devin",
  shared: "Thư mục chung",
}
export const agentName = (id: string) => AGENT[id] ?? id

type Tone = "ok" | "warn" | "bad" | "quiet"

export const FLAG: Record<Flag, { label: string; tone: Tone; why: string; one: string; many: (n: number) => string }> = {
  drifted: {
    label: "Bị sửa tại chỗ",
    tone: "bad",
    why: "Thư mục không còn giống bản đã triển khai. Có người, hoặc một công cụ khác, đã sửa nó.",
    one: "1 skill bị sửa sau khi triển khai",
    many: (n) => `${n} skill bị sửa sau khi triển khai`,
  },
  missing: {
    label: "Mất thư mục",
    tone: "bad",
    why: "Maski đã đặt skill ở đây nhưng thư mục không còn.",
    one: "1 skill mất thư mục đã triển khai",
    many: (n) => `${n} skill mất thư mục đã triển khai`,
  },
  ambiguous: {
    label: "ADE thấy nhiều bản",
    tone: "warn",
    why: "Một ADE đọc nhiều thư mục và gặp nhiều bản cùng tên, nên khó biết nó chạy bản nào.",
    one: "1 skill bị ADE thấy nhiều bản",
    many: (n) => `${n} skill bị ADE thấy nhiều bản`,
  },
  diverged: {
    label: "Nhiều bản khác nhau",
    tone: "warn",
    why: "Cùng một tên nhưng nội dung ở các thư mục khác nhau.",
    one: "1 skill đang có nhiều bản khác nhau",
    many: (n) => `${n} skill đang có nhiều bản khác nhau`,
  },
  candidate: {
    label: "Bản mới chờ xem",
    tone: "warn",
    why: "Kho nguồn có nội dung mới. Chưa có gì được triển khai.",
    one: "1 skill có bản mới chờ xem",
    many: (n) => `${n} skill có bản mới chờ xem`,
  },
  outdated: {
    label: "Chưa dùng bản mới nhất",
    tone: "quiet",
    why: "Trong kho đã có bản mới hơn bản đang triển khai.",
    one: "1 skill chưa dùng bản mới nhất",
    many: (n) => `${n} skill chưa dùng bản mới nhất`,
  },
  broken: {
    label: "Thư mục hỏng",
    tone: "bad",
    why: "Liên kết gãy, thiếu SKILL.md, hoặc thư mục quá lớn để đọc.",
    one: "1 skill có thư mục hỏng",
    many: (n) => `${n} skill có thư mục hỏng`,
  },
  malformed: {
    label: "Phần khai báo lỗi",
    tone: "warn",
    why: "Đầu file SKILL.md thiếu hoặc sai cú pháp, nên ADE có thể bỏ qua skill hoặc đọc sai mô tả.",
    one: "1 skill có phần khai báo lỗi",
    many: (n) => `${n} skill có phần khai báo lỗi`,
  },
  untracked: {
    label: "Chưa ghi nhận",
    tone: "quiet",
    why: "Có trên máy nhưng Maski chưa giữ bản nào.",
    one: "1 skill chưa ghi nhận",
    many: (n) => `${n} skill chưa ghi nhận`,
  },
}

export const CELL: Record<CellState, { label: string; tone: Tone }> = {
  empty: { label: "Không có", tone: "quiet" },
  inherited: { label: "Đọc từ thư mục khác", tone: "quiet" },
  untracked: { label: "Chưa ghi nhận", tone: "quiet" },
  inSync: { label: "Đúng bản", tone: "ok" },
  drifted: { label: "Bị sửa tại chỗ", tone: "bad" },
  ignored: { label: "Khác bản, đã bỏ qua", tone: "quiet" },
  missing: { label: "Mất thư mục", tone: "bad" },
  broken: { label: "Thư mục hỏng", tone: "bad" },
}

export const STATUS: Record<ReleaseStatus, { label: string; tone: Tone }> = {
  candidate: { label: "Chờ xem", tone: "warn" },
  ready: { label: "Dùng được", tone: "ok" },
  rejected: { label: "Đã từ chối", tone: "quiet" },
  snapshot: { label: "Bản giữ hộ", tone: "quiet" },
}

export const RISK: Record<RiskLevel, { label: string; tone: Tone }> = {
  low: { label: "Chỉ có chỉ dẫn", tone: "ok" },
  review: { label: "Nên đọc qua", tone: "warn" },
  high: { label: "Quyền mạnh", tone: "bad" },
}

const RULE: Record<string, string> = {
  downloadAndRun: "Tải về rồi chạy ngay",
  dynamicCode: "Chạy mã sinh lúc dùng",
  network: "Gọi ra mạng",
  credentials: "Đụng tới khoá hoặc mật khẩu",
  destructive: "Lệnh có thể xoá dữ liệu",
  persistence: "Tự chạy lại sau khi khởi động",
  packageSource: "Cài gói từ nguồn lạ",
  overrideInstructions: "Bảo agent bỏ qua chỉ dẫn khác",
  hooks: "Gắn lệnh tự chạy (hook)",
  allowedTools: "Tự cấp quyền dùng công cụ",
  autoShell: "Chạy lệnh ngay khi mở skill",
  hiddenCharacters: "Có ký tự ẩn",
  hiddenComment: "Có ghi chú ẩn mà ADE vẫn đọc",
  hiddenPadding: "Có khoảng trống che nội dung",
  encodedBlock: "Có khối chữ mã hoá",
  embeddedSecret: "Có thể chứa khoá bí mật",
  script: "Có file chạy được",
  uncoveredContent: "Có phần không đọc được",
  linkEscapes: "Liên kết trỏ ra ngoài thư mục",
  specialFile: "Có loại file đặc biệt",
  submodule: "Thiếu nội dung từ kho con",
  lfsPointer: "Thiếu file lớn (chỉ có con trỏ LFS)",
  windowsName: "Tên file không dùng được trên Windows",
  caseCollision: "Hai tên chỉ khác chữ hoa",
}
/** Several findings in one sentence. Only the first letter drops, so names such as ADE stay whole. */
export const rulesText = (codes: string[]) => codes.map((c) => ruleText(c).replace(/^./u, (x) => x.toLowerCase())).join(", ")
export const ruleText = (f: Pick<Finding, "rule"> | string) => RULE[typeof f === "string" ? f : f.rule] ?? String(typeof f === "string" ? f : f.rule)

export function lintText({ code, params: p }: Lint): string {
  switch (code) {
    case "missingFrontmatter":
      return "SKILL.md thiếu phần khai báo ở đầu file, ADE sẽ không nạp."
    case "invalidYaml":
      return "Phần khai báo sai cú pháp YAML; có ADE đọc được, có ADE bỏ qua."
    case "nameNotPortable":
      return `Tên “${p[0]}” chứa ký tự một số ADE không nhận.`
    case "nameDiffersFromFolder":
      return `Tên khai báo “${p[0]}” khác tên thư mục “${p[1]}”.`
    case "descriptionMissing":
      return "Thiếu mô tả, ADE không biết khi nào nên dùng."
    case "descriptionTooLong":
      return `Mô tả dài ${p[0]} ký tự, giới hạn là ${p[1]}. Phần dư bị cắt.`
    case "fieldIgnored":
      return `ADE này bỏ qua trường “${p[0]}”.`
    case "bodyLarge":
      return `Phần thân ước chừng ${Number(p[0]).toLocaleString("vi-VN")} token, nặng cho mỗi lần gọi.`
    default:
      return code
  }
}

export function noticeText({ code, params: p }: Notice): string {
  switch (code) {
    case "projectMissing":
      return "Thư mục dự án không còn trên máy."
    case "sameFolderTwice":
      return "Hai thay đổi cùng ghi vào một thư mục."
    case "outsideProject":
      return `Thư mục trong dự án là liên kết, nội dung sẽ được ghi ra ngoài dự án: ${p[0]}.`
    case "liveTooLarge":
      return "Thư mục hiện có quá lớn để giữ lại trước khi thay."
    case "liveUnreadable":
      return "Không đọc được thư mục hiện có."
    case "keepsOriginalAside":
      return "Thư mục cũ có phần Maski không ghi lại được, nên được cất nguyên để quay lui."
    case "localEdits":
      return "Ở đây có chỉnh sửa tay. Chúng được giữ thành một bản riêng trước khi thay."
    case "keepsUnknownVersion":
      return "Nội dung hiện có chưa được ghi nhận. Maski giữ lại một bản trước khi thay."
    case "replacesLink":
      return `Đang là liên kết tới ${p[0]}. Liên kết được thay bằng bản sao; nơi nó trỏ tới không bị đụng.`
    case "notReviewed":
      return "Bản này lấy từ bên ngoài và chưa ai xem."
    case "rejected":
      return "Bản này đã bị từ chối."
    case "agentSeesSeveral":
      return `ADE sẽ thấy thêm bản cùng tên ở ${p[0]}.`
    case "winnerUnclear":
      return `Không có tài liệu nói ADE chọn bản nào khi còn bản ở ${p[0]}.`
    case "shadowedBy":
      return `ADE sẽ dùng bản ở ${p[0]} thay vì bản này.`
    case "nothingToRemove":
      return "Không có gì để gỡ."
    case "testFailed":
      return `Lần thử gần nhất trên ${agentName(p[0] ?? "")} không đạt.`
    case "notTested":
      return `Chưa thử trên ${p.map(agentName).join(", ")}.`
    case "willNotLoad":
      return `ADE sẽ không nạp được: ${lintText({ code: p[0] ?? "", params: [], level: "error" })}`
    case "newAbilities":
      return `So với bản đang có, bản này thêm: ${rulesText(p)}.`
    case "highRisk":
      return "Bản này có quyền mạnh. Nên đọc phần Kiểm tra trước."
    case "namesNotPortable":
      return `Tên file không dùng được trên Windows: ${p.join(", ")}.`
    default:
      return code
  }
}

const ERROR: Record<string, [string, string?]> = {
  "app.unreachable": ["Không nối được với phần lõi", "Mở lại Maski. Nếu đang chạy bản phát triển, hãy chạy pnpm core."],
  "agent.unknown": ["Maski không biết ADE này"],
  "app.crashed": ["Phần lõi gặp lỗi bất ngờ", "Mở lại Maski. Thư mục skill không bị ảnh hưởng."],
  "attest.needsAgent": ["Chọn ADE đã thử"],
  "bundle.linkEscapes": ["Có liên kết trỏ ra ngoài thư mục skill"],
  "bundle.tooLarge": ["Thư mục quá lớn", "Maski nhận skill tối đa 64 MB."],
  "bundle.tooManyFiles": ["Thư mục có quá nhiều file"],
  "bundle.notDirectory": ["Đây không phải là thư mục"],
  "bundle.unsafePath": ["Có tên file không an toàn"],
  "content.notScanned": ["Thư mục này không còn trong lần quét gần nhất", "Bấm Quét lại rồi mở lại."],
  "db.failed": ["Không đọc được dữ liệu của Maski"],
  "db.notFound": ["Mục này không còn nữa"],
  "db.newerVersion": ["Dữ liệu thuộc bản Maski mới hơn", "Cập nhật Maski để mở."],
  "deploy.busy": ["Đang có một lượt triển khai khác", "Chờ nó xong rồi thử lại."],
  "deploy.needsAttention": ["Chưa đưa về được trạng thái cũ", "Lịch sử ghi rõ thư mục nào đang vướng và bản cũ nằm ở đâu."],
  "deploy.notStuck": ["Lượt này không còn vướng"],
  "deploy.stageMismatch": ["Nội dung chuẩn bị không khớp bản trong kho", "Chưa có gì bị thay. Hãy thử lại."],
  "deployment.notFound": ["Không thấy lượt triển khai này"],
  "drift.notManaged": ["Nơi này không do Maski triển khai"],
  "deploy.verifyFailed": ["Nội dung ghi ra không khớp", "Mọi thư mục đã được trả về như cũ."],
  "drift.nothingThere": ["Thư mục không còn ở đó"],
  "evidence.noRuns": ["File không có lượt chạy nào"],
  "evidence.notReadable": ["Không đọc được file", "File phải là JSON hoặc JUnit XML."],
  "evidence.unknownFormat": ["Chưa biết định dạng này", "Maski đọc kết quả của claude plugin eval, skill-creator, promptfoo và JUnit XML."],
  "io.failed": ["Không đọc hoặc ghi được file"],
  "io.denied": ["Không có quyền ghi vào thư mục này", "Kiểm tra quyền của thư mục rồi thử lại."],
  "io.notFound": ["Không thấy file hoặc thư mục"],
  "lock.contentDiffers": ["Kho nguồn trả về nội dung khác file khoá"],
  "lock.newerVersion": ["File khoá do bản Maski mới hơn ghi", "Cập nhật Maski để đọc."],
  "lock.noSource": ["File khoá không ghi nguồn của bản này"],
  "lock.notReadable": ["Không đọc được maski.lock.json"],
  "lock.nothingDeployed": ["Dự án chưa có skill nào do Maski triển khai"],
  "merge.markersLeft": ["Vẫn còn dấu xung đột trong file", "Xoá các dòng <<<<<<< và >>>>>>> sau khi chọn nội dung."],
  "merge.unresolved": ["Còn file chưa chọn cách trộn"],
  "objects.corrupt": ["Nội dung đã lưu bị hỏng trên đĩa", "Maski không triển khai bản này. Hãy ghi nhận lại từ một thư mục còn tốt."],
  "plan.blocked": ["Có việc phải xử lý trước khi triển khai"],
  "plan.needsReason": ["Cần ghi lý do"],
  "plan.nothingToDo": ["Mọi nơi đã đúng bản này"],
  "plan.stale": ["Thư mục vừa thay đổi", "Xem lại bản xem trước rồi triển khai lần nữa."],
  "process.notStarted": ["Không chạy được chương trình"],
  "process.timedOut": ["Chạy quá lâu nên đã dừng"],
  "process.cancelled": ["Đã dừng"],
  "project.isHome": ["Thư mục nhà không phải là một dự án"],
  "project.notFound": ["Không thấy dự án này"],
  "project.notFolder": ["Đường dẫn này không phải thư mục"],
  "release.noSkillFile": ["Không có file SKILL.md"],
  "release.notFound": ["Không thấy bản này"],
  "rollback.alreadyUndone": ["Lượt này đã được quay lui"],
  "rollback.notDone": ["Lượt này không quay lui được", "Nó chưa từng hoàn tất."],
  "rollback.changedSince": ["Thư mục đã thay đổi sau lượt này", "Quay lui lúc này sẽ làm mất thay đổi mới. Hãy xử lý phần sửa tay, hoặc quay lui lượt mới hơn trước."],
  "skill.badName": ["Tên skill không hợp lệ"],
  "skill.notFound": ["Không thấy skill này", "Có thể nó vừa bị xoá khỏi máy."],
  "source.badReference": ["Tên nhánh hoặc thẻ không hợp lệ"],
  "source.badUrl": ["Địa chỉ không hợp lệ", "Dùng dạng owner/repo hoặc đường dẫn https của kho Git."],
  "source.gitFailed": ["Git báo lỗi"],
  "source.needsLogin": ["Kho này cần đăng nhập", "Đăng nhập bằng gh auth login hoặc khoá SSH, rồi thử lại."],
  "source.noGit": ["Máy chưa cài Git"],
  "source.noReference": ["Kho không có nhánh hoặc thẻ này"],
  "source.notFound": ["Không thấy kho này", "Kiểm tra địa chỉ. Kho riêng tư cũng báo như vậy khi chưa đăng nhập."],
  "source.offline": ["Không nối được tới kho", "Kiểm tra mạng rồi thử lại."],
  "source.secretInUrl": ["Địa chỉ có chứa mật khẩu hoặc mã truy cập", "Bỏ phần đó ra khỏi địa chỉ, rồi đăng nhập bằng gh auth login hoặc khoá SSH."],
  "trial.notFound": ["Không thấy lượt thử này"],
  "trial.notReviewed": ["Bản này chưa được đọc và nhận", "Nhận nó ở màn Cập nhật trước khi cho ADE chạy thử."],
  "trial.agentNotSupported": ["ADE này không có lệnh chạy ngầm", "Mở thư mục thử và chạy bằng tay."],
  "trial.alreadyRunning": ["Lượt thử đang chạy"],
  "trial.noProgram": ["Không thấy lệnh của ADE này trên máy"],
  "trial.noPrompt": ["Cần nhập yêu cầu để thử"],
  "trial.oneLineOnly": ["ADE này trên Windows chỉ nhận yêu cầu một dòng", "Viết yêu cầu thành một dòng rồi chạy lại."],
  "windows.symlinkDenied": ["Windows chưa cho tạo liên kết", "Bật Developer Mode rồi thử lại."],
}
export const codeText = (code: string) => ERROR[code]?.[0] ?? `Có lỗi (${code})`
export function errorText(e: CoreError): { title: string; help: string } {
  const [title, help] = ERROR[e.code] ?? [`Có lỗi (${e.code})`]
  return { title, help: help ?? e.detail }
}

export const CAVEAT: Record<string, string> = {
  newerSchema: "File theo định dạng mới hơn bản Maski biết",
  partialRun: "Lượt chạy bị dở",
  modelUnknown: "File không ghi model nào",
  tokensMayBeCharacters: "Số token có thể là số ký tự",
  baselineIsOldVersion: "So với bản cũ, không phải với lúc không có skill",
  singleRun: "Chỉ một lượt chạy",
  severalProviders: "Tỉ lệ gộp nhiều model",
}
export const FORMAT: Record<string, string> = {
  claudePluginEval: "claude plugin eval",
  skillCreatorBenchmark: "skill-creator",
  grading: "skill-creator (một lượt)",
  promptfoo: "promptfoo",
  junit: "JUnit XML",
}
export const ARM: Record<ArmState, { label: string; tone: Tone }> = {
  ready: { label: "Sẵn sàng", tone: "quiet" },
  running: { label: "Đang chạy", tone: "warn" },
  done: { label: "Xong", tone: "ok" },
  failed: { label: "Lỗi", tone: "bad" },
  cancelled: { label: "Đã dừng", tone: "quiet" },
}
export type { Tone }
