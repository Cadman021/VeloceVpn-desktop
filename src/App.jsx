import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/tauri";
import { isTauri, getExtensionId } from "./platform.js";
import { useToast } from "./hooks/useToast.js";
import { useVpnConnection } from "./hooks/useVpnConnection.js";
import { ThemeProvider } from "./theme.jsx";
import { I18nProvider } from "./i18n.jsx";
import Toast from "./components/Toast.jsx";
import MainScreen from "./screens/MainScreen.jsx";
import LocationsScreen from "./screens/LocationsScreen.jsx";
import BypassScreen from "./screens/BypassScreen.jsx";
import SettingsScreen from "./screens/SettingsScreen.jsx";

function AppShell() {
  const { toast, showToast } = useToast();
  const vpn = useVpnConnection({ showToast });
  const [screen, setScreen] = useState("main"); // "main" | "locations" | "bypass" | "settings"
  const [bypassOrigin, setBypassOrigin] = useState("main");

  useEffect(() => {
    if (!isTauri()) return;
    // ID واقعی همین نصب افزونه (از کلید محلی dev مشتق می‌شود) — دیگر
    // در source hard-code نیست.
    const extensionId = getExtensionId();
    if (!extensionId) {
      console.warn("⚠️ no extension id available; skipping native host registration");
      return;
    }
    invoke("register_native_host", { extensionId })
      .then(() => console.log("✅ native host registered"))
      .catch((err) => console.error("❌ register_native_host failed:", err));
  }, []);

  // اگر اجرای قبلی (کرش / kill) پروکسی سیستم را روی یک پورت مرده جا گذاشته
  // باشد، Rust در استارتاپ آن را خاموش کرده؛ یک بار به کاربر بگوییم.
  useEffect(() => {
    if (!isTauri()) return;
    invoke("take_startup_repair")
      .then((repaired) => {
        if (repaired) {
          showToast(
            "A broken system proxy left by a previous crash was removed",
            "error",
            4000,
          );
        }
      })
      .catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const handler = () => setScreen("locations");
    window.addEventListener("veloce:location-gone", handler);
    return () => window.removeEventListener("veloce:location-gone", handler);
  }, []);

  // sync آیکون system tray با وضعیت واقعی اتصال
  useEffect(() => {
    if (!isTauri()) return;
    invoke("set_tray_connected", {
      connected: vpn.isConnected && !vpn.isReconnecting,
    }).catch(() => {});
  }, [vpn.isConnected, vpn.isReconnecting]);

  return (
    <>
      {screen === "main" && (
        <MainScreen
          vpn={vpn}
          onOpenLocations={() => setScreen("locations")}
          onOpenBypass={() => {
            setBypassOrigin("main");
            setScreen("bypass");
          }}
          onOpenSettings={() => setScreen("settings")}
        />
      )}
      {screen === "locations" && (
        <LocationsScreen
          vpn={vpn}
          onBack={() => setScreen("main")}
          showToast={showToast}
        />
      )}
      {screen === "bypass" && (
        <BypassScreen
          vpn={vpn}
          onBack={() => setScreen(bypassOrigin)}
          showToast={showToast}
        />
      )}
      {screen === "settings" && (
        <SettingsScreen
          vpn={vpn}
          onBack={() => setScreen("main")}
          onOpenBypass={() => {
            setBypassOrigin("settings");
            setScreen("bypass");
          }}
        />
      )}
      <Toast toast={toast} />
    </>
  );
}

export default function App() {
  return (
    <ThemeProvider>
      <I18nProvider>
        <AppShell />
      </I18nProvider>
    </ThemeProvider>
  );
}
