#!/usr/bin/env node
/**
 * scripts/build-backend.mjs
 * ─────────────────────────────────────────────────────────────────────────
 * بک‌اند پایتون + xray را به sidecar تائوری تبدیل می‌کند.
 *
 * پیش‌نیازها:
 *   - Python 3.11+ و pip
 *   - مسیر مخزن بک‌اند (همان Veloce-Githab که `main.py`/`config.py` دارد):
 *       VELOCE_BACKEND_SRC=C:\path\to\Veloce-Githab
 *   - Rust toolchain برای `rustc -vV` (target triple)
 *
 * مهارت‌ها: PyInstaller + zstd
 *
 * خروجی:
 *   src-tauri/binaries/backend-<target-triple>.exe
 *   src-tauri/binaries/xray.exe, geoip.dat, geosite.dat (اگر در بک‌اند موجود باشد)
 *
 * ساده‌تر: خودت می‌توانی `pyinstaller --onefile main.py` بزنی و خروجی را
 * همان‌جا rename/کپی کنی. این اسکریپت فقط برای تکرارپذیری است.
 */
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const backendSrc = process.env.VELOCE_BACKEND_SRC;

if (!backendSrc || !existsSync(backendSrc)) {
  console.error(
    [
      "❌ VELOCE_BACKEND_SRC تنظیم نشده یا وجود ندارد.",
      "",
      "   بک‌اند (main.py, config.py, ...) در همین ریپو نیست؛ جداگانه نگه‌داری می‌شود.",
      "   مثال:",
      "     PowerShell> $env:VELOCE_BACKEND_SRC='C:\\Users\\sina\\Desktop\\Veloce-Githab'",
      "     PowerShell> npm run backend",
      "",
      "   بدون آن، دستی این‌کار را بکن:",
      "     pip install -r requirements.txt pyinstaller",
      "     pyinstaller --onefile --name backend main.py",
      "     mv dist/backend.exe ../src-tauri/binaries/backend-<target-triple>.exe",
    ].join("\n"),
  );
  process.exit(1);
}

const triple = execFileSync("rustc", ["-vV"], { encoding: "utf8" })
  .split("\n")
  .find((l) => l.startsWith("host:"))
  .split(":")[1]
  .trim();
console.log(`🎯 target triple: ${triple}`);

const binaries = join(root, "src-tauri", "binaries");
mkdirSync(binaries, { recursive: true });

console.log("📦 running PyInstaller ...");
execFileSync(
  "pyinstaller",
  ["--noconfirm", "--onefile", "--name", "backend", "main.py"],
  { cwd: backendSrc, stdio: "inherit" },
);

const built = join(backendSrc, "dist", process.platform === "win32" ? "backend.exe" : "backend");
if (!existsSync(built)) {
  console.error(`❌ PyInstaller output not found: ${built}`);
  process.exit(1);
}
const sidecar = join(binaries, `backend-${triple}${process.platform === "win32" ? ".exe" : ""}`);
copyFileSync(built, sidecar);
console.log(`✅ sidecar → ${sidecar}`);

for (const name of ["xray.exe", "xray", "geoip.dat", "geosite.dat"]) {
  const src = resolve(backendSrc, name);
  if (existsSync(src)) {
    copyFileSync(src, join(binaries, name));
    console.log(`📄 copied ${name}`);
  }
}

console.log("🎉 backend sidecar ready. حالا `npm run build:desktop`.");
