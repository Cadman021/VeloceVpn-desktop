#!/usr/bin/env node
/**
 * scripts/prepare-sidecar.mjs
 * ─────────────────────────────────────────────────────────────────────────
 * مرحله‌ی prepare در CI: sidecar بک‌اند و xray را از یک artifact آماده برمی‌دارد
 * و در `src-tauri/binaries/` می‌گذارد تا `tauri build` یک نصب‌کننده‌ی
 * «کارکردی» بسازد.
 *
 * منبع artifact با متغیر `VELOCE_SIDECAR_ARTIFACT` (URL) یا پوشه‌ی محلیِ
 * `VELOCE_SIDECAR_DIR` تعیین می‌شود. فایل‌های لازم:
 *
 *   backend-x86_64-pc-windows-msvc.exe   (required)
 *   xray.exe                              (required)
 *   veloce-native-host.exe                (اختیاری ولی برای افزونه لازم)
 *   geoip.dat, geosite.dat                (در ریپو هست؛ اگر در artifact بود
 *                                           جایگزین می‌شود)
 *
 * نمونه‌ی استفاده در CI:
 *   env:
 *     VELOCE_SIDECAR_ARTIFACT: ${{ vars.VELOCE_SIDECAR_ARTIFACT }}
 *
 * چرا URL و نه commit؟ باینریِ ۳۷ مگابایتی در تاریخچه‌ی گیت نه باید باشد و
 * نه می‌تواند با راحتی به‌روز شود؛ یک artifact نسخه‌بندی‌شده همان کار را
 * می‌کند و ریپو سبک می‌ماند.
 *
 * حالت `--stub` (برای CI):
 *   Tauri در build.rs بررسی می‌کند که هر مسیرِ externalBin/resources وجود
 *   داشته باشد، حتی برای `cargo check`. باینری واقعی ۸۰ مگابایتی را برای
 *   یک type-check نمی‌خواهیم دانلود کنیم، پس فایل‌های خالی با همان نام‌ها
 *   ساخته می‌شوند. این فایل‌ها فقط برای عبور از بررسی مسیر هستند و هرگز
 *   نباید در بسته‌بندی استفاده شوند.
 *
 * خروج: 0 اگر sidecar آماده شد، 1 اگر نه (با پیام واضح برای skip در CI).
 */
import { execFileSync } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const dest = join(root, "src-tauri", "binaries");

const REQUIRED = ["xray.exe"];
const BACKEND_PATTERN = /^backend-(?!old).*\.exe$/i;
const OPTIONAL = ["veloce-native-host.exe", "geoip.dat", "geosite.dat"];

function fail(msg) {
  console.error(`❌ ${msg}`);
  process.exit(1);
}

function copyInto(srcDir, names) {
  let copied = 0;
  for (const name of names) {
    const src = join(srcDir, name);
    if (!existsSync(src)) continue;
    copyFileSync(src, join(dest, name));
    console.log(`  📄 ${name} (${(statSync(src).size / 1048576).toFixed(1)} MB)`);
    copied += 1;
  }
  return copied;
}

function collectFrom(dir, label) {
  console.log(`📦 sidecar source (${label}): ${dir}`);
  const files = readdirSync(dir);

  // نام درست، target triple را دارد (مثل backend-x86_64-pc-windows-msvc.exe).
  // نسخه‌های قدیمی/پشتیبان مثل backend-old.exe عمداً رد می‌شوند؛ اگر
  // چند کاندید باشد، جدیدترین انتخاب می‌شود و هشدار داده می‌شود.
  const candidates = files
    .filter((f) => BACKEND_PATTERN.test(f) && !/-(old|bak|backup)\b/i.test(f))
    .map((f) => ({ f, mtime: statSync(join(dir, f)).mtimeMs }))
    .sort((a, b) => b.mtime - a.mtime);

  if (!candidates.length) fail(`no backend-*.exe in ${dir}`);
  if (candidates.length > 1) {
    console.warn(
      `⚠️  ${candidates.length} backend binaries found; using the newest: ${candidates[0].f}`,
    );
  }
  const backend = candidates[0].f;

  const missing = REQUIRED.filter((n) => !files.includes(n));
  if (missing.length) fail(`missing required file(s) in ${dir}: ${missing.join(", ")}`);

  const copied = copyInto(dir, [backend, ...REQUIRED, ...OPTIONAL]);
  console.log(`✅ ${copied} file(s) copied to src-tauri/binaries/`);
}

mkdirSync(dest, { recursive: true });

// فایل‌هایی که tauri.conf.json (externalBin + resources) به آن‌ها اشاره می‌کند.
// نام sidecar شامل target triple است، پس از host خودِ rustc درمی‌آید.
const STUB_FILES = ["xray.exe", "veloce-native-host.exe"];

function currentTargetTriple() {
  try {
    const out = execFileSync("rustc", ["-vV"], { encoding: "utf8" });
    const host = out.split("\n").find((l) => l.startsWith("host:"));
    return host ? host.split(":")[1].trim() : null;
  } catch {
    return null;
  }
}

if (process.argv.includes("--stub")) {
  const triple = currentTargetTriple();
  if (!triple) fail("rustc not found — cannot determine the sidecar target triple");

  const ext = triple.includes("windows") ? ".exe" : "";
  const stubs = [`backend-${triple}${ext}`, ...STUB_FILES];
  for (const name of stubs) {
    const path = join(dest, name);
    if (existsSync(path)) {
      console.log(`  · ${name} already present, left as is`);
      continue;
    }
    writeFileSync(path, "");
    console.log(`  · ${name} (empty stub)`);
  }
  console.log("✅ stub sidecar created — cargo check only, do not package this");
  process.exit(0);
}

const url = (process.env.VELOCE_SIDECAR_ARTIFACT || "").trim();
const localDir = (process.env.VELOCE_SIDECAR_DIR || "").trim();

if (url) {
  if (!/^https:\/\//.test(url)) fail("VELOCE_SIDECAR_ARTIFACT must be an https URL");

  // artifact ممکن است zip باشد؛ در هر دو حالت کار می‌کند.
  const tmp = join(root, ".sidecar-download");
  mkdirSync(tmp, { recursive: true });
  const archive = join(tmp, "sidecar.zip");
  console.log(`⬇️  downloading sidecar artifact ...`);

  // token برای artifactهای خصوصی؛ دانلود public به آن نیازی ندارد.
  const token = process.env.VELOCE_SIDECAR_TOKEN || process.env.GITHUB_TOKEN || "";
  const args = ["-fsSL", "--retry", "3", "-o", archive];
  if (token) args.push("-H", `Authorization: Bearer ${token}`);
  args.push(url);
  try {
    execFileSync("curl", args, { stdio: "inherit" });
  } catch {
    fail("download failed — check VELOCE_SIDECAR_ARTIFACT");
  }

  try {
    execFileSync("unzip", ["-o", "-q", archive, "-d", tmp], { stdio: "inherit" });
  } catch {
    fail("artifact is not a zip — upload the sidecar as a zip archive");
  }
  collectFrom(tmp, "downloaded");
} else if (localDir) {
  const dir = resolve(localDir);
  if (!existsSync(dir)) fail(`VELOCE_SIDECAR_DIR does not exist: ${dir}`);
  collectFrom(dir, "local");
} else {
  fail(
    [
      "no sidecar source configured.",
      "",
      "  Set one of:",
      "    VELOCE_SIDECAR_ARTIFACT=https://.../sidecar.zip",
      "    VELOCE_SIDECAR_DIR=C:\\path\\to\\binaries",
      "",
      "  Or build it locally first:",
      "    $env:VELOCE_BACKEND_SRC='C:\\path\\to\\Veloce VPN'; npm run backend",
      "    $env:VELOCE_NATIVE_HOST_SRC='C:\\path\\to\\native-host'; npm run native-host",
    ].join("\n"),
  );
}
