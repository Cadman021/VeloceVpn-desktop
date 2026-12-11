#!/usr/bin/env node
/**
 * scripts/build-native-host.mjs
 * ─────────────────────────────────────────────────────────────────────────
 * `veloce-native-host.exe` را از سورس همین مخزن می‌سازد (فاز ۱، کار 1.7):
 *     src-tauri/src/bin/veloce-native-host.rs
 *
 * سورس دیگر بیرون از مخزن نیست؛ همان هستهٔ veloce_vpn (fetch استاتیک +
 * verify امضا + lifecycle xray) را که اپ دسکتاپ استفاده می‌کند.
 *
 * خروجی در src-tauri/binaries/veloce-native-host.exe گذاشته می‌شود تا
 * تائوری آن را در resources نصب کند و register_native_host ثبتش کند.
 */
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const crate = join(root, "src-tauri");
const out = join(crate, "binaries", "veloce-native-host.exe");

execFileSync("cargo", ["build", "--release", "--bin", "veloce-native-host"], {
  cwd: crate,
  stdio: "inherit",
});

// خروجی cargo روی ویندوز .exe دارد، روی لینوکس/مک نه — job لینوکس CI
// دقیقاً سر همین پسوند می‌خوابید. مقصد کپی (همان .exe در binaries/) ثابت
// می‌ماند چون tauri.conf.json در resources همان مسیر را نام برده.
const exeSuffix = process.platform === "win32" ? ".exe" : "";
const built = join(crate, "target", "release", `veloce-native-host${exeSuffix}`);
if (!existsSync(built)) {
  console.error(`❌ build output missing: ${built}`);
  process.exit(1);
}
mkdirSync(join(crate, "binaries"), { recursive: true });
copyFileSync(built, out);
console.log(`✅ native host → ${out}`);
