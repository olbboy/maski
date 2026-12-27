import { type ChildProcess, execFileSync, spawn } from "node:child_process"
import { chmodSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs"
import { createServer } from "node:net"
import { tmpdir } from "node:os"
import path from "node:path"

/**
 * A made-up machine for the real core: its own home folder with several agents, skills that agree,
 * skills that differ, one broken file, a stand-in `claude` command and a Git repository to update from.
 * Nothing here touches the home folder of whoever runs the tests.
 */
export class Machine {
  readonly url: string
  readonly dir: string
  private readonly server: ChildProcess
  private constructor(dir: string, port: number, server: ChildProcess) {
    this.dir = dir
    this.server = server
    this.url = `http://127.0.0.1:${port}`
  }

  static async start(port = 0, fill: (m: Files) => void = furnish, dir = mkdtempSync(path.join(realpathSync(tmpdir()), "maski-e2e-"))) {
    fill(new Files(dir))
    port ||= await freePort()
    const args = ["run", "-q", "-p", "maski-cli", "--features", "dev-server", "--", "serve", "--port", String(port), "--machine", dir]
    const server = spawn("cargo", args, { cwd: path.resolve(import.meta.dirname, "../../.."), stdio: ["ignore", "ignore", "inherit"] })
    const m = new Machine(dir, port, server)
    for (let i = 0; i < 600; i++) {
      if (await m.call("about").then(() => true, () => false)) return m
      if (server.exitCode !== null) break
      await new Promise((r) => setTimeout(r, 100))
    }
    server.kill()
    throw new Error(`the core did not start on port ${port}`)
  }

  get files() {
    return new Files(this.dir)
  }

  // biome-ignore lint/suspicious/noExplicitAny: tests read whatever part of the answer they need
  async call(method: string, params: object = {}): Promise<any> {
    const res = await fetch(`${this.url}/api/${method}`, { method: "POST", headers: { "x-maski": "1", connection: "close" }, body: JSON.stringify(params) })
    const body = await res.json()
    if (!res.ok) throw new Error(`${method}: ${JSON.stringify(body)}`)
    return body
  }

  stop(keep = false) {
    this.server.kill()
    if (!keep) rmSync(this.dir, { recursive: true, force: true })
  }
}

const freePort = () =>
  new Promise<number>((done) => {
    const s = createServer().listen(0, "127.0.0.1", () => {
      const { port } = s.address() as { port: number }
      s.close(() => done(port))
    })
  })

export const text = (name: string, description: string, body: string) => `---\nname: ${name}\ndescription: ${description}\n---\n\n${body}\n`

export class Files {
  readonly dir: string
  constructor(dir: string) {
    this.dir = dir
  }

  write(rel: string, content: string) {
    const p = path.join(this.dir, rel)
    mkdirSync(path.dirname(p), { recursive: true })
    writeFileSync(p, content)
    return p
  }

  skill(folder: string, name: string, description: string, body: string) {
    this.write(`home/${folder}/skills/${name}/SKILL.md`, text(name, description, body))
  }

  command(name: string, script: string) {
    chmodSync(this.write(`bin/${name}`, `#!/bin/sh\n${script}\n`), 0o755)
  }

  /** Commits files to the stand-in for a GitHub repository and returns its address. */
  publish(files: Record<string, string>, message: string) {
    const repo = path.join(this.dir, "upstream")
    mkdirSync(repo, { recursive: true })
    const git = (...args: string[]) =>
      execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", ...args], { cwd: repo, env: { ...process.env, GIT_CONFIG_GLOBAL: "/dev/null" }, stdio: "pipe" })
    git("init", "-q", "-b", "main")
    for (const [rel, content] of Object.entries(files)) this.write(`upstream/${rel}`, content)
    git("add", "-A")
    git("commit", "-q", "-m", message)
    return `file://${repo}`
  }
}

const COMMIT = "# Viết commit\n\n1. Đọc phần thay đổi đang chờ.\n2. Viết một dòng tóm tắt dưới 60 ký tự.\n3. Nêu lý do ở thân, không kể lại mã."
const REVIEW = "# Soát mã\n\nĐọc thay đổi, tìm lỗi làm sai kết quả trước, góp ý cách viết sau.\n\n| Mức | Nghĩa |\n|---|---|\n| Nặng | Sai dữ liệu, mất dữ liệu |\n| Nhẹ | Khó đọc |"

const SHARED: [string, string, string][] = [
  ["bang-gia", "Dùng khi cần dựng bảng giá từ một danh sách gói dịch vụ", "Dựng bảng, ghi rõ đơn vị và ngày áp dụng."],
  ["doc-pdf", "Dùng khi cần lấy chữ và bảng ra khỏi tệp PDF", "Chạy `scripts/extract.py` rồi soát lại từng bảng."],
  ["giong-thuong-hieu", "Dùng khi viết nội dung công khai theo giọng của công ty", "Câu ngắn. Không hô khẩu hiệu."],
  ["ghi-chu-phat-hanh", "Dùng khi soạn ghi chú phát hành từ danh sách thay đổi", "Nhóm theo việc người dùng thấy được."],
  ["kiem-tra-truy-cap", "Dùng khi rà một màn hình về tương phản, bàn phím và nhãn đọc", "Đo từng mục, ghi số đo thật."],
  ["toi-uu-sql", "Dùng khi một câu truy vấn chạy chậm", "Đọc kế hoạch chạy trước khi thêm chỉ mục."],
  ["viet-test", "Dùng khi cần viết kiểm thử cho hành vi đã có", "Viết kiểm thử hỏng trước, rồi mới sửa mã."],
  ["ve-so-do", "Dùng khi cần vẽ sơ đồ luồng từ mã nguồn", "Mỗi hộp phải chỉ được về một tệp thật."],
]

export function furnish(f: Files) {
  for (const a of [".claude", ".codex", ".cursor", ".gemini"]) mkdirSync(path.join(f.dir, "home", a), { recursive: true })
  for (const [name, description, body] of SHARED) f.skill(".claude", name, description, body)
  for (const [name, description, body] of SHARED.slice(0, 5)) f.skill(".agents", name, description, body)
  f.write("home/.claude/skills/doc-pdf/scripts/extract.py", "import subprocess\nsubprocess.run(['pdftotext', '-layout', 'in.pdf'])\n")
  f.skill(".claude", "viet-commit", "Dùng khi cần viết nội dung commit", COMMIT)
  f.skill(".codex", "viet-commit", "Dùng khi cần viết nội dung commit", `${COMMIT}\n4. Không nhắc tên công cụ đã dùng.`)
  f.skill(".cursor", "viet-commit", "Dùng khi cần viết nội dung commit", COMMIT.replace("60", "72"))
  f.skill(".claude", "soat-ma", "Dùng khi cần soát một thay đổi trước khi gộp", REVIEW)
  f.skill(".agents", "soat-ma", "Dùng khi cần soát một thay đổi trước khi gộp", `${REVIEW}\n\nLuôn chạy kiểm thử trước.`)
  f.write("home/.claude/skills/ban-nhap/SKILL.md", "---\nname: ban-nhap\ndescription: [hỏng\n---\nChưa xong\n")
  f.command("claude", 'case "$1" in --version) echo "2.9.0 (stand-in)"; exit;; esac\nsleep 0.3\nif ls .claude/skills >/dev/null 2>&1; then echo "Đã làm theo skill:"; tail -n 1 .claude/skills/*/SKILL.md; else echo "Tự làm, không có skill."; fi\necho xong > ket-qua.txt')
  mkdirSync(path.join(f.dir, "work/trang-chu/.claude"), { recursive: true })
}
