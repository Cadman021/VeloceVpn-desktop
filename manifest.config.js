import { defineManifest } from "@crxjs/vite-plugin";
import pkg from "./package.json";

export default defineManifest({
  manifest_version: 3,
  name: "Veloce VPN",
  version: pkg.version,
  description: "Fast & secure VPN powered by Xray",
  key: "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAs/NOWBQsvvhoQmq3It/zuTSdjzUS1T3DnaZj6tgyet4Dm2WQgPA7AjxdtGyzKCWrWyIqBtiLZMSbvhg/nmvljH1Ws/CkJPGw8Lq7fTQvVg6AfLvNuUzAOkuGHbYGoJSAdp1ss757QhBlzB5wiBKNi2Ev8ogW/uPUoVIZ5fhJNSaY72ZKMvPRHuMUPUkBaEu5zhr96E8v8KKkynBtZLA4TQMbRhcGXr/R7ZQxsESAPzP+9WaXIa74GZdSxhYg3kPdx666f2Tu7RytL9pxy4LtA9vMvmgXl4n8fcH0nL20ssMNoNX8S2yhJSCnLlc2uFY4YTD+JMQHJHMaGQp/oaMkswIDAQAB",
  permissions: ["proxy", "storage", "nativeMessaging"],
  host_permissions: [
    "https://api.honeyface.ir/*",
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