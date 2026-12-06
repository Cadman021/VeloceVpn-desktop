import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// https://tauri.app/v1/guides/getting-started/setup/vite
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  // ID افزونه از کلیدِ محلی مشتق می‌شود و فقط در build (نه dev) در
  // دسترسه؛ `define` تضمین می‌کند حتی وقتی متغیر تعریف نشده باشد
  // import.meta.env هم خالی inline نشه. نام کلید باید دقیقاً همانی باشد
  // که src/platform.js می‌خواند (VITE_EXTENSION_ID)؛ وگرنه مقدار همیشه
  // خالی inline می‌شود و ثبت native host بی‌صدا رد می‌شود.
  define: {
    "import.meta.env.VITE_EXTENSION_ID": JSON.stringify(
      process.env.VITE_EXTENSION_ID || "",
    ),
  },
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
  },
  envPrefix: ["VITE_", "TAURI_"],
  build: {
    target: process.env.TAURI_PLATFORM === "windows" ? "chrome105" : "safari13",
    minify: !process.env.TAURI_DEBUG ? "esbuild" : false,
    sourcemap: !!process.env.TAURI_DEBUG,
  },
});