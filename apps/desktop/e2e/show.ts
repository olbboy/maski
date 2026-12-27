// Runs the core on a made-up, lived-in machine until stopped: node e2e/show.ts [port] [fresh]
import { liveIn } from "./lived-in.ts"
import { Machine } from "./machine.ts"

const m = await Machine.start(Number(process.argv[2] ?? 4418))
if (process.argv[3] !== "fresh") await liveIn(m)
console.log(`ready ${m.url} ${m.dir}`)
process.on("SIGTERM", () => {
  m.stop()
  process.exit()
})
await new Promise(() => {})
