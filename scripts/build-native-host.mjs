#!/usr/bin/env node
/**
 * scripts/build-native-host.mjs
 * ─────────────────────────────────────────────────────────────────────────
 * `veloce-native-host.exe` را می‌سازد؛ پلی که افزونه‌ی مرورگر را به بک‌اند
 * محلی (127.0.0.1:8000) وصل می‌کند.
 *
 * منبع این باینری در ریپو نیست. اگر پوشه‌ی سورس را داری:
 *     VELOCE_NATIVE_HOST_SRC=C:\path\to\native-host npm run native-host
 *
 * یا اگر باینری آماده‌ی خودت را داری، فقط کپی کن:
 *     src-tauri/binaries/veloce-native-host.exe
 */
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const src = process.env.VELOCE_NATIVE_HOST_SRC;
const out = join(root, "src-tauri", "binaries", "veloce-native-host.exe");

if (!src || !existsSync(src)) {
  console.error(
    [
      "❌ VELOCE_NATIVE_HOST_SRC تنظیم نشده.",
      "",
      "   سورس veloce-native-host در این ریپو نیست (فقط باینری کنار sidecar).",
      "   یا سورس را با این متغیر بده، یا باینری آماده را دستی قرار بده:",
      "     src-tauri/binaries/veloce-native-host.exe",
    ].join("\n"),
  );
  process.exit(1);
}

mkdirSync(dirname(out), { recursive: true });
execFileSync("cargo", ["build", "--release"], { cwd: src, stdio: "inherit" });
const built = join(src, "target", "release", "veloce-native-host.exe");
if (!existsSync(built)) {
  console.error(`❌ build output missing: ${built}`);
  process.exit(1);
}
copyFileSync(built, out);
console.log(`✅ native host → ${out}`);
