import path from "node:path"
import tailwindcss from "@tailwindcss/vite"
import react from "@vitejs/plugin-react"
import { defineConfig } from "vitest/config"

const core = process.env.MASKI_CORE ?? "http://127.0.0.1:4417"

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: { "@": path.resolve(import.meta.dirname, "src") } },
  clearScreen: false,
  server: {
    host: "127.0.0.1",
    port: Number(process.env.PORT ?? 1420),
    strictPort: true,
    // Without the desktop shell the page talks to the real core through this proxy.
    proxy: { "/api": { target: core, changeOrigin: true } },
  },
  build: { target: "safari16.4", chunkSizeWarningLimit: 900 },
  test: { include: ["src/**/*.test.ts"] },
})
