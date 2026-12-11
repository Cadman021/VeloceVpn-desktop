import { useI18n } from "../i18n.jsx";
import { ShieldIcon } from "./icons.jsx";

function Switch({ checked, available, onChange }) {
  return (
    <label className="switch" onClick={(e) => e.stopPropagation()}>
      <input
        type="checkbox"
        checked={checked}
        disabled={!available}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span className="slider" />
    </label>
  );
}

// variant="card" (خانه): کارت AdBlock با آیکن، سوئیچ بالا-راست و زیرنویس DNS.
// variant="row" (تنظیمات): عنوان + توضیح سمت چپ، سوئیچ سمت راست.
export default function AdblockToggle({
  checked, available, onChange, variant = "card",
}) {
  const { t } = useI18n();
  const title = available ? undefined : "AdBlock data not available on this backend";

  if (variant === "row") {
    return <Switch checked={checked} available={available} onChange={onChange} />;
  }

  return (
    <div
      className="mini-card"
      title={title}
      onClick={() => available && onChange(!checked)}
      style={{ cursor: available ? "pointer" : "default" }}
    >
      <div className="mini-card-top">
        <span className="mini-card-icon">
          <ShieldIcon />
        </span>
        <Switch checked={checked} available={available} onChange={onChange} />
      </div>
      <div className="mini-card-title">{t("adblock")}</div>
      <div className="mini-card-sub">
        {checked ? t("dnsFilterOn") : t("dnsFilterOff")}
      </div>
    </div>
  );
}
