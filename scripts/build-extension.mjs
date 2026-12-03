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
  // اولویت ۱: کلید خصوصی (PEM) در متغیر محیطی — همان چیزی که در CI به
  // عنوان سکرت VELOCE_EXTENSION_KEY ست می‌شود. اگر این را نادیده بگیریم،
  // هر اجرای CI کلید موقت می‌سازد و ID افزونه بین نسخه‌ها عوض می‌شود.
  const fromEnv = (process.env.VELOCE_EXTENSION_KEY || "").trim();
  if (fromEnv) {
    if (!fromEnv.includes("PRIVATE KEY")) {
      throw new Error(
        "VELOCE_EXTENSION_KEY is set but does not look like a PEM private key",
      );
    }
    console.log("🔑 using signing key from VELOCE_EXTENSION_KEY");
    return fromEnv;
  }

  // اولویت ۲: فایل محلی (gitignore شده) برای توسعه‌ی روزمره.
  if (existsSync(keyPath)) return readFileSync(keyPath, "utf8").trim();

  // اولویت ۳: ساخت کلید تازه — فقط برای بیلد محلی بدون کلید.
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
  // Chrome's rule: SHA-256 of the SPKI DER, first 16 bytes, every hex digit
  // mapped 0→a, 1→b, … f→p. `parseInt(c, 16)` handles a–f too; using
  // `Number.isInteger(+c)` would leave those hex letters unconverted and
  // yield a wrong ID.
  const hex = createHash("sha256")
    .update(Buffer.from(b64, "base64"))
    .digest("hex")
    .slice(0, 32);
  const alphabet = "abcdefghijklmnop";
  return [...hex].map((c) => alphabet[parseInt(c, 16)]).join("");
}

// نام متغیر envِ کلید خصوصی ورودی، و نام متغیر کلید عمومیِ خروجی، عمداً
// متفاوت‌اند. اگر هر دو یکی باشند، مقدار عمومی روی کلید خصوصی بازنویسی
// می‌شود و اجرای بعدی (یا همان اجرا) کلید را گم می‌کند.
const pem = ensureKey();
const pub = publicKeyB64(pem);
const extId = extensionIdFromPublicKey(pub);
console.log(`🆔 extension id: ${extId}`);

// manifest.config.js کلید عمومی را از VELOCE_EXTENSION_PUBKEY می‌خواند؛
// VELOCE_EXTENSION_KEY (خصوصی) دست‌نخورده می‌ماند تا دوباره قابل استفاده باشد.
process.env.VELOCE_EXTENSION_PUBKEY = pub;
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
