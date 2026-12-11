import { useState } from "react";
import Flag from "./Flag.jsx";
import { useI18n } from "../i18n.jsx";
import { ChevronRightIcon, ShieldCheckIcon, CopyIcon } from "./icons.jsx";

export default function LocationCard({ meta, realIp, isConnected = false, onClick }) {
  const { t } = useI18n();
  const [copied, setCopied] = useState(false);
  const ping = typeof meta?.ping === "number" && meta.ping > 0 ? meta.ping : null;

  const handleCopy = async (e) => {
    e.stopPropagation();
    if (!realIp) return;
    try {
      await navigator.clipboard.writeText(realIp);
      setCopied(true);
      setTimeout(() => setCopied(false), 1400);
    } catch {
      /* کلیپ‌بورد در دسترس نیست (مثلاً مجوز) — بی‌صدا رد شو */
    }
  };

  return (
    <div className="location-card" onClick={onClick}>
      <div className="card-row">
        <div className="card-info">
          <Flag countryCode={meta?.countryCode} />
          <div style={{ minWidth: 0 }}>
            <div className="location-name-row">
              <span className="location-name">{meta?.country || t("selectLocation")}</span>
              {ping != null && <span className="location-ping">{ping} ms</span>}
            </div>
            <div className="sub-text">{meta?.city || t("clickToChoose")}</div>
          </div>
        </div>
        <span className="chev-icon chev">
          <ChevronRightIcon />
        </span>
      </div>
      <div className="ip-box">
        <span className="ip-left">
          <ShieldCheckIcon className={isConnected ? undefined : "muted"} />
          {t("yourIp")}
        </span>
        <span className={`ip-value ${isConnected ? "is-connected" : ""}`}>
          {realIp === null ? <span className="skeleton" /> : realIp}
          {realIp != null && (
            <button
              type="button"
              className="copy-btn"
              title={t("copyIp")}
              onClick={handleCopy}
            >
              <CopyIcon />
            </button>
          )}
          {copied && <span style={{ fontSize: 10, color: "var(--success)", fontFamily: "var(--font-ui)" }}>✓</span>}
        </span>
      </div>
    </div>
  );
}
