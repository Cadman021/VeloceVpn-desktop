#!/usr/bin/env node
/**
 * scripts/prepare-sidecar.mjs — از فاز ۱ (1.1.0) فقط «رانتایم Xray»
 * ─────────────────────────────────────────────────────────────────────────
 * دیگر sidecar پایتون وجود ندارد؛ xray مستقیم توسط Rust اجرا می‌شود و
 * native host از سورس همین مخزن ساخته می‌شود (`npm run native-host`).
 * این اسکریپت فقط xray.exe و geodata را آماده می‌کند تا `tauri build`
 * یک نصب‌کنندهٔ کارکردی بسازد.
 *
 * منبع با متغیر `VELOCE_XRAY_ARTIFACT` (URL zip) یا پوشهٔ محلیِ
 * `VELOCE_XRAY_DIR` تعیین می‌شود (نام‌های قدیمی VELOCE_SIDECAR_*
 * هنوز خوانده می‌شوند تا مستندات قدیمی نشکند).
 *
 *   xray.exe                 (required)
 *   geoip.dat, geosite.dat   (در ریپو commit شده‌اند؛ اگر در artifact
 *                             بودند جایگزین می‌شوند)
 *
 * حالت `--stub` (برای CI):
 *   Tauri در build.rs بررسی می‌کند که هر مسیر resources وجود داشته
 *   باشد، حتی برای `cargo check`. فایل‌های خالی با همان نام‌ها ساخته
 *   می‌شوند و هرگز نباید بسته‌بندی شوند.
 *
 * خروج: 0 اگر رانتایم آماده شد، 1 اگر نه (با پیام واضح برای skip در CI).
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
const OPTIONAL = ["geoip.dat", "geosite.dat"];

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
  console.log(`📦 xray source (${label}): ${dir}`);
  const files = readdirSync(dir);

  const missing = REQUIRED.filter((n) => !files.includes(n));
  if (missing.length) fail(`missing required file(s) in ${dir}: ${missing.join(", ")}`);

  const copied = copyInto(dir, [...REQUIRED, ...OPTIONAL]);
  console.log(`✅ ${copied} file(s) copied to src-tauri/binaries/`);
}

mkdirSync(dest, { recursive: true });

// فایل‌هایی که tauri.conf.json (resources) به آن‌ها اشاره می‌کند و
// build.rs برای cargo check وجودشان را می‌خواهد. native host هم stub
// می‌شود؛ در بیلد واقعی `npm run native-host` آن را از سورس می‌سازد.
const STUB_FILES = ["xray.exe", "veloce-native-host.exe"];

if (process.argv.includes("--stub")) {
  for (const name of STUB_FILES) {
    const path = join(dest, name);
    if (existsSync(path)) {
      console.log(`  · ${name} already present, left as is`);
      continue;
    }
    writeFileSync(path, "");
    console.log(`  · ${name} (empty stub)`);
  }
  console.log("✅ stub runtime created — cargo check only, do not package this");
  process.exit(0);
}

const url = (process.env.VELOCE_XRAY_ARTIFACT || process.env.VELOCE_SIDECAR_ARTIFACT || "").trim();
const localDir = (process.env.VELOCE_XRAY_DIR || "").trim();

if (url) {
  if (!/^https:\/\//.test(url)) fail("VELOCE_XRAY_ARTIFACT must be an https URL");

  const tmp = join(root, ".sidecar-download");
  mkdirSync(tmp, { recursive: true });
  const archive = join(tmp, "xray.zip");
  console.log(`⬇️  downloading xray runtime ...`);

  const token = process.env.VELOCE_SIDECAR_TOKEN || process.env.GITHUB_TOKEN || "";
  const args = ["-fsSL", "--retry", "3", "-o", archive];
  if (token) args.push("-H", `Authorization: Bearer ${token}`);
  args.push(url);
  try {
    execFileSync("curl", args, { stdio: "inherit" });
  } catch {
    fail("download failed — check VELOCE_XRAY_ARTIFACT");
  }

  // استخراج کراس‌پلتفرم: روی ویندوز `unzip` در PATH نیست (خطای گمراه‌کننده‌ی
  // «not a zip»)، ولی bsdtar به‌صورت tar.exe در System32 هست و zip را هم
  // باز می‌کند؛ روی لینوکس/مک tar استاندارد همان کار را می‌کند.
  const extractAttempts = [
    ["tar", ["-xf", archive, "-C", tmp]],
    ["unzip", ["-o", "-q", archive, "-d", tmp]],
  ];
  let extracted = false;
  for (const [cmd, args] of extractAttempts) {
    try {
      execFileSync(cmd, args, { stdio: "inherit" });
      extracted = true;
      break;
    } catch {
      // ابزار بعدی را امتحان کن
    }
  }
  if (!extracted) {
    fail("artifact is not a readable zip — upload the xray runtime as a zip archive containing xray.exe");
  }
  collectFrom(tmp, "downloaded");
} else if (localDir) {
  const dir = resolve(localDir);
  if (!existsSync(dir)) fail(`VELOCE_XRAY_DIR does not exist: ${dir}`);
  collectFrom(dir, "local");
} else {
  fail(
    [
      "no xray runtime source configured.",
      "",
      "  Set one of:",
      "    VELOCE_XRAY_ARTIFACT=https://.../xray.zip",
      "    VELOCE_XRAY_DIR=C:\\path\\to\\binaries",
      "",
      "  xray.exe (from Xray-core releases) is not committed to this repo.",
    ].join("\n"),
  );
}
