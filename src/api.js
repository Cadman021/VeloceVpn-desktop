// src/api.js — لایهٔ دادهٔ جدید (فاز ۱، کار 1.5)
//
// دیگر HTTP محلی روی پورت ۸۰۰۰ و توکن Bearer وجود ندارد.
// - دسکتاپ: همه‌چیز از commandهای Rust می‌آید (fetch استاتیک + verify امضا
//   + اجرای xray داخل خود اپ).
// - افزونه: همان کارها از طریق native messaging (اَکشن‌های NEW-NATIVE).

function invokeTauri(cmd, args = {}) {
  return import("@tauri-apps/api/tauri").then((m) => m.invoke(cmd, args));
}

function nativeSend(action, payload = {}) {
  return new Promise((resolve, reject) => {
    chrome.runtime.sendMessage({ action, ...payload }, (res) => {
      if (chrome.runtime.lastError) {
        reject(new Error(chrome.runtime.lastError.message));
      } else if (res && (res.ok === false || res.success === false)) {
        reject(new Error(res.error || "native_failed"));
      } else {
        resolve(res?.data ?? res);
      }
    });
  });
}

export const api = {
  // {countries: [...], count, stale}
  getLocations: () => {
    if (isTauriRuntime()) return invokeTauri("fetch_locations");
    return nativeSend("GET_LOCATIONS");
  },

  // {port, adblock_used} — خطاها کد پایدار برمی‌گردانند:
  // config_not_found / config_signature_invalid / config_fetch_failed /
  // xray_start_failed
  startProxy: (configId, adblock) => {
    if (isTauriRuntime()) {
      return invokeTauri("connect_to_server", { configId, adblock });
    }
    return nativeSend("CONNECT", { configId, adblock });
  },

  stopProxy: () => {
    if (isTauriRuntime()) return invokeTauri("disconnect_vpn");
    return nativeSend("DISCONNECT").catch(() => null);
  },

  // {running, config_id, adblock, port}
  proxyStatus: () => {
    if (isTauriRuntime()) return invokeTauri("get_vpn_status");
    return nativeSend("STATUS");
  },

  // در معماری جدید «در دسترس بودن» adblock per-server است و در لحظهٔ
  // connect تشخیص داده می‌شود (downgrade). همیشه true.
  adblockAvailable: async () => true,

  fetchRealIp: () =>
    fetch(`https://api.ipify.org?format=json&t=${Date.now()}`)
      .then((r) => {
        if (!r.ok) throw new Error("ip_fetch_failed");
        return r.json();
      })
      .then((d) => d.ip)
      .catch(() => "Unknown"),

  // سرعت واقعی دانلود و آپلود از داخل تونل (اندازه‌گیری در Rust).
  // هر جهت ممکن است مستقل null باشد؛ خطا هم null برمی‌گرداند تا UI
  // صادقانه «—» نشان دهد.
  getSpeed: () => {
    if (isTauriRuntime()) return invokeTauri("measure_speed");
    return nativeSend("SPEED").catch(() => ({ download_bps: null, upload_bps: null }));
  },

  // آخرین نسخهٔ پایدار از Releases گیت‌هاب. فقط دسکتاپ (افزونه از
  // native host این را ندارد). خروجی: {current, latest, has_update, url, release_notes}
  checkForUpdates: () => {
    if (isTauriRuntime()) return invokeTauri("check_for_updates");
    return Promise.reject(new Error("update_check_unsupported"));
  },
};

function isTauriRuntime() {
  return typeof window !== "undefined" && "__TAURI_METADATA__" in window;
}
