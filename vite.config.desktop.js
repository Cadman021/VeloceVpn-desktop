import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// ID افزونه از کلیدِ محلی مشتق می‌شود. منبع حقیقت `build:ext` است که آن را
// در dist-extension/.extension-id می‌نویسد. ترتیب متغیر محیطی، سپس فایل.
//
// این fallback ضروری است: `tauri build` قبل از خودش
// beforeBuildCommand (`vite build`) را اجرا می‌کند که هیچ env ندارد؛
// بدون این، dist با ID خالی بازنویسی می‌شد و ثبت native host بی‌صدا
// رد می‌شد (باگ نسخه‌ی نصب‌شده).
function resolveExtensionId() {
  const fromEnv = (process.env.VITE_EXTENSION_ID || "").trim();
  if (/^[a-z]{32}$/.test(fromEnv)) return fromEnv;
  try {
    const root = dirname(fileURLToPath(import.meta.url));
    const idFile = join(root, "dist-extension", ".extension-id");
    if (existsSync(idFile)) {
      const id = readFileSync(idFile, "utf8").trim();
      if (/^[a-z]{32}$/.test(id)) return id;
    }
  } catch {
    /* بیلد بدون ID ادامه می‌دهد؛ فقط هشدار می‌دهد */
  }
  return "";
}

// https://tauri.app/v1/guides/getting-started/setup/vite
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  // `define` تضمین می‌کند حتی وقتی مقدار خالی است، import.meta.env هم
  // خالی inline نشه. نام کلید باید دقیقاً همانی باشد که src/platform.js
  // می‌خواند (VITE_EXTENSION_ID).
  define: {
    "import.meta.env.VITE_EXTENSION_ID": JSON.stringify(resolveExtensionId()),
  },
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
  },
  envPrefix: ["VITE_", "TAURI_"],
  build: {
    // Vite 8 (Rolldown) + esbuild ترانسپایلِ safari13 را پشتیبانی نمی‌کنند؛
    // اپ روی WebView2 (کرومیوم) است و fallback غیر ویندوز هم WKWebView مدرن
    // می‌گیرد، پس es2022 کافی است.
    target: process.env.TAURI_PLATFORM === "windows" ? "chrome105" : "es2022",
    minify: !process.env.TAURI_DEBUG ? "esbuild" : false,
    sourcemap: !!process.env.TAURI_DEBUG,
  },
});