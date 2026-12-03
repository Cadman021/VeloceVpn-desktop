#!/usr/bin/env node
/**
 * scripts/build-desktop.mjs
 * فرانت دسکتاپ را بیلد می‌کند با ID افزونه‌ای که `npm run build:ext` ساخته،
 * تا ثبت native messaging همیشه با ID واقعیِ نصب‌شده بخورد.
 *
 * اگر build:ext هنوز اجرا نشده باشد، ID خالی می‌ماند، ثبت native host با
 * هشدار رد می‌شود ولی اپ بیلد می‌شود.
 */
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const idFile = join(root, "dist-extension", ".extension-id");

let extensionId = "";
if (existsSync(idFile)) {
  extensionId = readFileSync(idFile, "utf8").trim();
  console.log(`🆔 extension id: ${extensionId}`);
} else {
  console.warn("⚠️  dist-extension/.extension-id missing — run `npm run build:ext` first.");
  console.warn("    building without an extension id; native messaging registration will be skipped.");
}

execFileSync(process.execPath, [join(root, "node_modules/vite/bin/vite.js"), "build", "--config", "vite.config.desktop.js"], {
  stdio: "inherit",
  cwd: root,
  env: { ...process.env, VITE_EXTENSION_ID: extensionId },
});
