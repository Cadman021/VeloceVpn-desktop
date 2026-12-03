import Flag from "./Flag.jsx";
import { useI18n } from "../i18n.jsx";

export default function LocationCard({ meta, realIp, onClick }) {
  const { t } = useI18n();
  return (
    <div className="location-bubble" onClick={onClick}>
      <div className="card-row">
        <div className="card-info">
          <Flag countryCode={meta?.countryCode} />
          <div>
            <div className="location-name">{meta?.country || t("selectLocation")}</div>
            <div className="sub-text">{meta?.city || t("clickToChoose")}</div>
          </div>
        </div>
        <div style={{ color: "var(--text-secondary)" }}>❯</div>
      </div>
      <div className="ip-box">
        <span>{t("yourIp")}</span>
        <span>{realIp === null ? <span className="skeleton" /> : realIp}</span>
      </div>
    </div>
  );
}
