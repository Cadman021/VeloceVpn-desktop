import { defineManifest } from "@crxjs/vite-plugin";
import pkg from "./package.json";

// `key` = کلید عمومی DER/base64 افزونه. کلید خصوصی (VELOCE_EXTENSION_KEY)
// هرگز به manifest نمی‌رود؛ scripts/build-extension.mjs فقط کلید عمومیِ
// مشتق‌شده را در VELOCE_EXTENSION_PUBKEY می‌گذارد.
const key = process.env.VELOCE_EXTENSION_PUBKEY || undefined;

export default defineManifest({
  manifest_version: 3,
  name: "Veloce VPN",
  version: pkg.version,
  description: "Fast & secure VPN powered by Xray",
  ...(key ? { key } : {}),
  permissions: ["proxy", "storage", "nativeMessaging"],
  host_permissions: [
    "http://127.0.0.1:8000/*",
    "https://api.ipify.org/*",
    "https://flagcdn.com/*",
  ],
  icons: {
    16: "icons/icon16-on.png",
    48: "icons/icon48-on.png",
    128: "icons/icon128-on.png",
  },
  action: {
    default_popup: "index.html",
    default_title: "Veloce VPN — Disconnected",
    default_icon: {
      16: "icons/icon16-off.png",
      48: "icons/icon48-off.png",
      128: "icons/icon128-off.png",
    },
  },
  background: {
    service_worker: "src/background.js",
    type: "module",
  },
});
