import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

// 画面は ui/ に置き、dist/ に書き出す。Tauri は dist/ を exe に入れる（tauri.conf.json の frontendDist）
export default defineConfig({
  root: "ui",
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: { outDir: "../dist", emptyOutDir: true, target: "es2022" },
  test: { root: ".", include: ["ui/src/**/*.test.ts"] },
});
