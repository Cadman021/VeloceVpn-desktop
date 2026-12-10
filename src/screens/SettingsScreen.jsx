import { useI18n, LANGUAGES } from "../i18n.jsx";
import { useTheme } from "../theme.jsx";
import AdblockToggle from "../components/AdblockToggle.jsx";
import { ListIcon } from "../components/icons.jsx";
import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/tauri";
import { isTauri, openExternal } from "../platform.js";
import { api } from "../api.js";

const APP_VERSION = "1.1.0";
const GITHUB_PROFILE = "https://github.com/Cadman021";

function openLink(url) {
  // خطای باز کردن لینک نباید صفحه را بشکند (مثلاً در افزونه)
  openExternal(url).catch((err) => console.warn("openExternal failed:", err));
}

export default function SettingsScreen({ vpn, onBack, onOpenBypass }) {
  const { t, lang, setLang } = useI18n();
  const { theme, setTheme } = useTheme();
  const [autoStart, setAutoStart] = useState(false);

  // وضعیت بررسی به‌روزرسانی
  // idle | checking | up-to-date | available | error
  const [updateState, setUpdateState] = useState("idle");
  const [updateInfo, setUpdateInfo] = useState(null);

  useEffect(() => {
    // در افزونه (بدون Tauri) commandی وجود ندارد؛ بدون guard هر بار
    // باز کردن تنظیمات یک rejection در console می‌گذارد.
    if (!isTauri()) return;
    invoke("get_autostart_state").then(setAutoStart).catch(console.error);
  }, []);

  useEffect(() => {
    // بررسی خودکار یک‌بار هنگام باز کردن تنظیمات
    if (!isTauri()) return;
    checkUpdates();
  }, []);

  async function checkUpdates() {
    if (!isTauri()) return;
    setUpdateState("checking");
    try {
      const info = await api.checkForUpdates();
      setUpdateInfo(info);
      setUpdateState(info?.has_update ? "available" : "up-to-date");
    } catch (err) {
      console.warn("update check failed:", err);
      setUpdateState("error");
    }
  }

  const handleToggleAutostart = async (e) => {
    const newValue = e.target.checked;
    try {
      await invoke("set_autostart", { enable: newValue });
      setAutoStart(newValue);
    } catch (err) {
      console.error("Failed to toggle autostart:", err);
    }
  };

  const renderUpdateRow = () => {
    if (updateState === "checking") {
      return (
        <span className="update-status">{t("checkingForUpdates")}</span>
      );
    }
    if (updateState === "available" && updateInfo) {
      return (
        <button
          className="update-btn update-btn--available"
          onClick={() => openLink(updateInfo.url)}
        >
          {t("updateAvailable")} {updateInfo.latest} ›
        </button>
      );
    }
    return (
      <button
        className="update-btn"
        disabled={updateState === "checking"}
        onClick={checkUpdates}
      >
        {updateState === "error"
          ? t("checkFailed")
          : updateState === "up-to-date"
            ? t("upToDate")
            : t("checkForUpdates")}
      </button>
    );
  };

  return (
    <div className="screen">
      <div className="header">
        <div className="back-btn" onClick={onBack}>
          ❮
        </div>
        <div className="brand-title">{t("settings")}</div>
        <div />
      </div>

      <div className="scroll-list" style={{ flex: 1 }}>
        <div className="settings-section">
          <div className="settings-row" style={{ cursor: "default" }}>
            <span className="settings-row-label">{t("adblock")}</span>
            <AdblockToggle
              checked={vpn.adblockOn}
              available={vpn.adblockAvailable}
              onChange={vpn.toggleAdblock}
            />
          </div>

          <div className="settings-row" style={{ cursor: "default" }}>
            <span className="settings-row-label">
              {t("startOnBoot") || "Start on System Startup"}
            </span>
            <label className="switch">
              <input
                type="checkbox"
                checked={autoStart}
                onChange={handleToggleAutostart}
              />
              <span className="slider" />
            </label>
          </div>

          <div className="settings-row" onClick={onOpenBypass}>
            <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
              <ListIcon style={{ width: 16, height: 16 }} />
              <span className="settings-row-label">{t("bypassList")}</span>
            </div>
            <span style={{ color: "var(--text-secondary)" }}>❯</span>
          </div>
        </div>

        <div className="settings-section">
          <div className="settings-row" style={{ cursor: "default" }}>
            <span className="settings-row-label">{t("language")}</span>
            <select
              className="settings-select"
              value={lang}
              onChange={(e) => setLang(e.target.value)}
            >
              {LANGUAGES.map((l) => (
                <option key={l.code} value={l.code}>
                  {l.label}
                </option>
              ))}
            </select>
          </div>

          <div className="settings-row" style={{ cursor: "default" }}>
            <span className="settings-row-label">{t("theme")}</span>
            <div className="theme-pill-group">
              <button
                className={`theme-pill ${theme === "dark" ? "active" : ""}`}
                onClick={() => setTheme("dark")}
              >
                {t("dark")}
              </button>
              <button
                className={`theme-pill ${theme === "light" ? "active" : ""}`}
                onClick={() => setTheme("light")}
              >
                {t("light")}
              </button>
            </div>
          </div>
        </div>

        {/* ── به‌روزرسانی ── */}
        <div className="settings-section">
          <div className="settings-row" style={{ cursor: "default" }}>
            <span className="settings-row-label">
              {t("version")} v{updateInfo?.current || APP_VERSION}
            </span>
            {renderUpdateRow()}
          </div>
        </div>

        <div className="settings-section">
          <a
            className="settings-row"
            href="#"
            style={{ textDecoration: "none", display: "flex" }}
          >
            <span className="settings-row-label">{t("privacyPolicy")}</span>
            <span className="settings-link">❯</span>
          </a>
          <a
            className="settings-row"
            href="#"
            style={{ textDecoration: "none", display: "flex" }}
          >
            <span className="settings-row-label">{t("termsOfService")}</span>
            <span className="settings-link">❯</span>
          </a>
        </div>
      </div>

      <div className="settings-footer">
        <div>v{APP_VERSION}</div>
        <button
          type="button"
          className="powered-by-link"
          onClick={() => openLink(GITHUB_PROFILE)}
          title={GITHUB_PROFILE}
        >
          {t("poweredBy")}
        </button>
      </div>
    </div>
  );
}
