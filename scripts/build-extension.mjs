#!/usr/bin/env node
/**
 * scripts/build-extension.mjs
 * ─────────────────────────────────────────────────────────────────────────
 * بیلد افزونه‌ی کروم بدون هیچ کلیدِ commit‌شده.
 *
 *  - اگر فایل `veloce-extension-key.pem` (کلید خصوصی PKCS#8) وجود داشته
 *    باشد، از آن استفاده می‌شود.
 *  - اگر نباشد، یک جفت‌کلید RSA تازه ساخته می‌شود (.gitignore شده) تا هر
 *    توسعه‌دهنده ID پایدارِ خودش را داشته باشد و native-messaging کار کند.
 *  - ID افزونه = ۳۲ کاراکتر اول SHA-256 کلید عمومی، با a↔0 … p↔f.
 *  - ID به‌صورت VITE_EXTENSION_ID به بیلد دسکتاپ تزریق می‌شود و manifest
 *    کروم هم با `key` (کلید عمومی) pin می‌شود تا ID بین بیلدها ثابت بماند.
 *
 * استفاده:
 *    node scripts/build-extension.mjs
 */
import { execFileSync } from "node:child_process";
import {
  createHash,
  generateKeyPairSync,
  createPublicKey,
} from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const keyPath = join(root, "veloce-extension-key.pem");

function ensureKey() {
  if (existsSync(keyPath)) return readFileSync(keyPath, "utf8").trim();
  const { privateKey } = generateKeyPairSync("rsa", {
    modulusLength: 2048,
    publicExponent: 0x10001,
  });
  const pem = privateKey.export({ type: "pkcs8", format: "pem" });
  writeFileSync(keyPath, pem, { mode: 0o600 });
  console.log("🔑 new dev signing key created: veloce-extension-key.pem (gitignored)");
  return pem.trim();
}

/** DER (SPKI base64) کلید عمومی؛ همان رشته‌ای که در manifest.key می‌آید. */
function publicKeyB64(pem) {
  return createPublicKey(pem)
    .export({ type: "spki", format: "der" })
    .toString("base64");
}

function extensionIdFromPublicKey(b64) {
  const hex = createHash("sha256")
    .update(Buffer.from(b64, "base64"))
    .digest("hex")
    .slice(0, 32);
  const alphabet = "abcdefghijklmnop";
  return [...hex]
    .map((c) => (Number.isInteger(+c) && c !== "" ? alphabet[+c] : c))
    .join("");
}

const pem = ensureKey();
const pub = publicKeyB64(pem);
const extId = extensionIdFromPublicKey(pub);
console.log(`🆔 extension id: ${extId}`);

// manifest.config.js کلید را از این متغیر محیطی می‌خواند تا در سورس نباشد.
process.env.VELOCE_EXTENSION_KEY = pub;
process.env.VITE_EXTENSION_ID = extId;

execFileSync(process.execPath, [join(root, "node_modules/vite/bin/vite.js"), "build", "--config", "vite.config.ext.js"], {
  stdio: "inherit",
  cwd: root,
  env: process.env,
});

// ID در یک فایل کنار بیلد برای اسکریپت‌های دیگر (native host) نگه داشته می‌شود
writeFileSync(join(root, "dist-extension/.extension-id"), extId, "utf8");

console.log("✅ extension built → dist-extension/");
console.log("   load via chrome://extensions → “Load unpacked” → dist-extension");
console.log("   برای ساخت .crx: chrome://extensions → Pack extension");
