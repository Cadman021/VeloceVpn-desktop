import { useI18n } from "../i18n.jsx";
import { PowerIcon, ArrowRightIcon } from "./icons.jsx";

// برچسب نمایشی پروتکل واقعی کانفیگ انتخاب‌شده (اسکیم URI از بک‌اند).
const PROTOCOL_LABELS = {
  vless: "VLESS",
  vmess: "VMess",
  trojan: "Trojan",
  ss: "Shadowsocks",
  shadowsocks: "Shadowsocks",
  hysteria2: "Hysteria2",
  hysteria: "Hysteria",
  tuic: "TUIC",
  wireguard: "WireGuard",
};

const STATUS_KEY_MAP = {
  "Disconnected": "disconnected",
  "Connecting...": "connecting",
  "Connected": "connected",
  "Reconnecting...": "reconnecting",
  "Switching...": "switching",
};

// هیرو خانه طبق دیزاین: بج وضعیت + تیتر بزرگ + خط WireGuard/تایمر +
// دکمهٔ پیل Connect/Disconnect با دایرهٔ پاور.
export default function PowerButton({
  isConnected, isReconnecting, isTransitioning, statusText, elapsed, protocol, onClick,
}) {
  const { t } = useI18n();
  const protocolKey = typeof protocol === "string" ? protocol.toLowerCase() : "";
  const protocolLabel =
    PROTOCOL_LABELS[protocolKey] || (protocolKey ? protocolKey.toUpperCase() : null);
  const displayStatus = STATUS_KEY_MAP[statusText] ? t(STATUS_KEY_MAP[statusText]) : statusText;

  const connected = isConnected && !isReconnecting;
  const pillState = isReconnecting
    ? "is-reconnecting"
    : connected
      ? "is-connected"
      : "";

  const heading = isReconnecting
    ? displayStatus
    : connected
      ? t("tunnelEncrypted")
      : isTransitioning
        ? displayStatus
        : t("trafficExposed");

  const buttonLabel = isTransitioning && !isConnected
    ? displayStatus
    : connected || isReconnecting
      ? t("disconnect")
      : t("connectToVpn");

  const pillClass = [
    "status-pill",
    connected ? "is-connected" : "",
    isReconnecting ? "is-reconnecting" : "",
  ].filter(Boolean).join(" ");

  const btnClass = [
    "power-pill",
    pillState,
    isTransitioning ? "is-loading" : "",
  ].filter(Boolean).join(" ");

  const timer = elapsed || "00:00:00";

  return (
    <div className="hero">
      <span className={pillClass}>
        <span className="dot" />
        {displayStatus}
      </span>
      <div className="hero-heading">{heading}</div>
      <div className="hero-sub">
        {protocolLabel || t("wireGuard")} · {timer}
      </div>
      <button
        type="button"
        className={btnClass}
        disabled={isTransitioning}
        onClick={onClick}
      >
        <span className="power-circle">
          <PowerIcon />
        </span>
        <span className="power-label">{buttonLabel}</span>
        {connected ? (
          <span className="power-state">{t("active")}</span>
        ) : (
          <span className="power-arrow flip-rtl">
            <ArrowRightIcon />
          </span>
        )}
      </button>
    </div>
  );
}
