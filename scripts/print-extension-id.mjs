#!/usr/bin/env node
/**
 * scripts/print-extension-id.mjs
 * ID افزونه‌ای را که از کلید محلی/دِو مشتق می‌شود چاپ می‌کند.
 * برای ست کردن VITE_EXTENSION_ID موقع بیلد دسکتاپ به‌صورت دستی.
 */
import { createHash, createPublicKey } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const keyPath = join(root, "veloce-extension-key.pem");

if (!existsSync(keyPath)) {
  const built = join(root, "dist-extension", ".extension-id");
  if (existsSync(built)) {
    console.log(readFileSync(built, "utf8").trim());
    process.exit(0);
  }
  console.error("❌ no key yet — run `npm run build:ext` first.");
  process.exit(1);
}

const pem = readFileSync(keyPath, "utf8");
const der = createPublicKey(pem).export({ type: "spki", format: "der" });
const alphabet = "abcdefghijklmnop";
const id = [...createHash("sha256").update(der).digest("hex").slice(0, 32)]
  .map((c) => alphabet[parseInt(c, 16)])
  .join("");
console.log(id);
