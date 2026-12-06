// src/background.js — فاز ۱ (1.7)
//
// native host جدید (src-tauri/src/bin/veloce-native-host.rs در همین
// مخزن) خودش fetch + verify امضا + اجرای xray را انجام می‌دهد؛ دیگر
// بک‌اند پایتون و HTTP محلی و توکن وجود ندارد. نقش این سرویس‌ورکر فقط
// دو چیز است:
//   ۱) پاسخ‌گویی به اکشن‌های فرانت از طریق native messaging
//   ۲) ست/پاک‌کردن chrome.proxy برای پروکسیِ خودِ مرورگر

let nativePort = null;

function getNativePort() {
  if (nativePort) return nativePort;
  nativePort = chrome.runtime.connectNative("com.veloce.vpn");
  nativePort.onDisconnect.addListener(() => {
    nativePort = null;
    if (chrome.runtime.lastError) {
      console.error("Native host disconnected:", chrome.runtime.lastError.message);
    }
  });
  return nativePort;
}

function callNativeOnce(action, payload = {}) {
  return new Promise((resolve, reject) => {
    let port;
    try {
      port = getNativePort();
    } catch (e) {
      reject(e);
      return;
    }
    const cleanup = () => {
      try { port.onMessage.removeListener(listener); } catch { /* noop */ }
      try { port.onDisconnect.removeListener(onDisc); } catch { /* noop */ }
    };
    const listener = (msg) => {
      cleanup();
      msg.ok ? resolve(msg.data) : reject(new Error(msg.error));
    };
    // اگر هاست بمیرد، قول نباید برای همیشه معلق بماند (همان Loading بی‌نهایت)؛
    // reject می‌کنیم تا کالر خطای معنادار نشان دهد.
    const onDisc = () => {
      cleanup();
      reject(new Error("native_host_disconnected"));
    };
    port.onMessage.addListener(listener);
    port.onDisconnect.addListener(onDisc);
    try {
      port.postMessage({ action, ...payload });
    } catch (e) {
      cleanup();
      reject(e);
    }
  });
}

// ورکر MV3 بعد از suspend با پورت مرده بیدار می‌شود (getNativePort همان
// آبجکت کهنه را برمی‌گرداند)؛ آن‌وقت ping و connect هر دو می‌میرند تا ریلود.
// روی خطای قطع‌شده، پورت را دور می‌اندازیم و فقط یک بار با پورت تازه retry.
async function callNative(action, payload = {}) {
  try {
    return await callNativeOnce(action, payload);
  } catch (e) {
    const msg = String((e && e.message) || e);
    if (/disconnect|closed|port|native/i.test(msg)) {
      nativePort = null;
      return callNativeOnce(action, payload);
    }
    throw e;
  }
}

function setToolbarIcon(connected) {
  const suffix = connected ? "on" : "off";
  chrome.action.setIcon({
    path: {
      16: `icons/icon16-${suffix}.png`,
      48: `icons/icon48-${suffix}.png`,
      128: `icons/icon128-${suffix}.png`,
    },
  });
  chrome.action.setTitle({
    title: connected ? "Veloce VPN — Connected" : "Veloce VPN — Disconnected",
  });
}

function syncIconWithRealProxyState() {
  chrome.proxy.settings.get({ incognito: false }, (config) => {
    const isActive = config?.value?.mode === "fixed_servers";
    setToolbarIcon(isActive);
  });
}

chrome.runtime.onStartup.addListener(syncIconWithRealProxyState);
chrome.runtime.onInstalled.addListener(syncIconWithRealProxyState);

// اکشن‌هایی که مستقیم به native host فوروارد می‌شوند — همان API جدید
// (api.js در افزونه از همین مسیر می‌رود).
const FORWARDED_ACTIONS = ["GET_LOCATIONS", "CONNECT", "DISCONNECT", "STATUS", "SPEED"];

chrome.runtime.onMessage.addListener((request, sender, sendResponse) => {
  if (FORWARDED_ACTIONS.includes(request.action)) {
    const { action, ...payload } = request;
    callNative(action, payload)
      .then((data) => sendResponse({ ok: true, data }))
      .catch((err) => sendResponse({ ok: false, error: err.message }));
    return true;
  }

  if (request.action === "PING") {
    callNative("PING", { host: request.host, port: request.port })
      .then((data) => sendResponse({ success: true, ping: data?.ping }))
      .catch((err) => sendResponse({ success: false, error: err.message }));
    return true;
  }

  // CONNECT قبلاً توسط api.startProxy (فوروارد بالا) انجام شده و پورت
  // واقعی SOCKS برگشته؛ اینجا فقط پروکسیِ خود مرورگر ست می‌شود.
  if (request.action === "ENABLE_PROXY") {
    const port = Number(request.port) || 27080;
    const bypassList = Array.from(new Set(["localhost", "127.0.0.1", ...(request.bypassList || [])]));
    chrome.proxy.settings.set(
      {
        value: {
          mode: "fixed_servers",
          rules: { singleProxy: { scheme: "socks5", host: "127.0.0.1", port }, bypassList },
        },
        scope: "regular",
      },
      () => {
        setToolbarIcon(!chrome.runtime.lastError);
        sendResponse({ success: !chrome.runtime.lastError });
      },
    );
    return true;
  }

  if (request.action === "DISABLE_PROXY") {
    callNative("DISCONNECT")
      .catch(() => {}) // اگه xray از قبل خاموش بوده، مهم نیست
      .then(() => {
        chrome.proxy.settings.clear({ scope: "regular" }, () => {
          setToolbarIcon(false);
          sendResponse({ success: !chrome.runtime.lastError });
        });
      });
    return true;
  }

  if (request.action === "GET_PROXY_STATE") {
    chrome.proxy.settings.get({ incognito: false }, (config) => {
      const isActive = config?.value?.mode === "fixed_servers";
      setToolbarIcon(isActive);
      sendResponse({ isActive });
    });
    return true;
  }
});
