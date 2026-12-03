import { useI18n } from "../i18n.jsx";

export default function AdblockToggle({ checked, available, onChange }) {
  const { t } = useI18n();
  return (
    <div
      className="adblock-container"
      title={available ? undefined : "AdBlock data not available on this backend"}
    >
      <label className="switch">
        <input
          type="checkbox"
          checked={checked}
          disabled={!available}
          onChange={(e) => onChange(e.target.checked)}
        />
        <span className="slider" />
      </label>
      <span className="adblock-text">{t("adblock")}</span>
    </div>
  );
}
