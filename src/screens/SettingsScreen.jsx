import { useI18n, LANGUAGES } from "../i18n.jsx";
import { useTheme } from "../theme.jsx";
import AdblockToggle from "../components/AdblockToggle.jsx";
import {
  BackIcon,
  ListIcon,
  ChevronRightIcon,
  ChevronDownIcon,
  MoonIcon,
  SunIcon,
} from "../components/icons.jsx";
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

  const bypassCount = (vpn.bypassDomains || []).filter(
    (d) => d !== "localhost" && d !== "127.0.0.1",
  ).length;

  const renderUpdateRow = () => {
    if (updateState === "checking") {
      return <span className="update-status">{t("checkingForUpdates")}</span>;
    }
    if (updateState === "available" && updateInfo) {
      return (
        <button
          type="button"
          className="update-pill update-pill--available"
          onClick={() => openLink(updateInfo.url)}
        >
          {t("updateAvailable")} {updateInfo.latest}
        </button>
      );
    }
    return (
      <button
        type="button"
        className="update-pill"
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
      <div className="header-sub">
        <button type="button" className="square-btn" onClick={onBack} title={t("back")}>
          <BackIcon className="flip-rtl" />
        </button>
        <div className="header-title">{t("settings")}</div>
        <div />
      </div>

      <div className="scroll-list" style={{ gap: 0 }}>
        <div className="settings-section">
          <div className="section-label">{t("protectionStartup")}</div>
          <div className="settings-group">
            <div className="settings-row">
              <div className="settings-row-text">
                <span className="settings-row-label">{t("adblock")}</span>
                <div className="settings-row-desc">{t("adblockDesc")}</div>
              </div>
              <AdblockToggle
                variant="row"
                checked={vpn.adblockOn}
                available={vpn.adblockAvailable}
                onChange={vpn.toggleAdblock}
              />
            </div>

            <div className="settings-row">
              <div className="settings-row-text">
                <span className="settings-row-label">{t("startOnBoot")}</span>
                <div className="settings-row-desc">{t("startOnBootDesc")}</div>
              </div>
              <label className="switch">
                <input
                  type="checkbox"
                  checked={autoStart}
                  onChange={handleToggleAutostart}
                />
                <span className="slider" />
              </label>
            </div>

            <div className="settings-row clickable" onClick={onOpenBypass}>
              <div className="settings-row-left">
                <span className="settings-row-icon">
                  <ListIcon />
                </span>
                <span className="settings-row-label">{t("bypassList")}</span>
              </div>
              <div className="settings-row-right">
                <span className="settings-row-meta">
                  {bypassCount} {t("domains")}
                </span>
                <span className="chev-icon chev">
                  <ChevronRightIcon />
                </span>
              </div>
            </div>
          </div>
        </div>

        <div className="settings-section">
          <div className="section-label">{t("appearanceLanguage")}</div>
          <div className="settings-group">
            <div className="settings-row">
              <span className="settings-row-label">{t("language")}</span>
              <span className="select-wrap">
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
                <span className="select-chev">
                  <ChevronDownIcon />
                </span>
              </span>
            </div>

            <div className="settings-row">
              <span className="settings-row-label">{t("theme")}</span>
              <div className="theme-pill-group">
                <button
                  type="button"
                  className={`theme-pill ${theme === "dark" ? "active" : ""}`}
                  onClick={() => setTheme("dark")}
                >
                  <MoonIcon />
                  {t("dark")}
                </button>
                <button
                  type="button"
                  className={`theme-pill ${theme === "light" ? "active" : ""}`}
                  onClick={() => setTheme("light")}
                >
                  <SunIcon />
                  {t("light")}
                </button>
              </div>
            </div>
          </div>
        </div>

        <div className="settings-section">
          <div className="section-label">{t("about")}</div>
          <div className="settings-group">
            <div className="settings-row">
              <span className="settings-row-label">{t("version")}</span>
              <div className="settings-row-right">
                <span className="version-text">
                  v{updateInfo?.current || APP_VERSION}
                </span>
                {renderUpdateRow()}
              </div>
            </div>

            <a
              className="settings-row clickable"
              href="#"
              onClick={(e) => e.preventDefault()}
            >
              <span className="settings-row-label">{t("privacyPolicy")}</span>
              <span className="chev-icon chev">
                <ChevronRightIcon />
              </span>
            </a>
          </div>
        </div>
      </div>

      <div className="settings-footer">
        <div className="settings-version">v{APP_VERSION}</div>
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
