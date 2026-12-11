import { useState } from "react";
import { useI18n } from "../i18n.jsx";
import { BackIcon, ListIcon, GlobeIcon, PlusIcon, XIcon } from "../components/icons.jsx";

export default function BypassScreen({ vpn, onBack, showToast }) {
  const { t } = useI18n();
  const [domainInput, setDomainInput] = useState("");
  const [domainError, setDomainError] = useState("");

  const safeDomainsList = (vpn?.bypassDomains || []).filter(
    (d) => d !== "localhost" && d !== "127.0.0.1",
  );

  const cleanDomain = (raw) =>
    raw
      .trim()
      .toLowerCase()
      .replace(/^https?:\/\//, "")
      .replace(/^www\./, "")
      .split("/")[0];

  const handleAddDomain = (e) => {
    e.preventDefault();
    setDomainError("");

    const cleaned = cleanDomain(domainInput);
    if (!cleaned) return;

    const domainRegex = /^([a-z0-9]([a-z0-9-]*[a-z0-9])?\.)+[a-z]{2,}$/i;
    if (!domainRegex.test(cleaned)) {
      setDomainError(t("invalidDomain") || "Invalid domain format");
      return;
    }

    if (vpn.bypassDomains.includes(cleaned)) {
      setDomainError(t("domainAlreadyExists") || "Domain already exists");
      return;
    }

    vpn.addBypassDomain(cleaned);
    setDomainInput("");
    showToast?.(`${cleaned} added`, "success");
  };

  const handleRemoveDomain = (domain) => {
    vpn.removeBypassDomain(domain);
    showToast?.(`${domain} removed`, "info");
  };

  return (
    <div className="screen">
      <div className="header-sub">
        <button type="button" className="square-btn" onClick={onBack} title={t("back")}>
          <BackIcon className="flip-rtl" />
        </button>
        <div className="header-title">{t("bypassList")}</div>
        <div />
      </div>

      <div className="info-card">
        <div className="info-card-head">
          <ListIcon />
          <span className="info-card-title">{t("splitTunneling")}</span>
          <span className="mini-card-count">
            {safeDomainsList.length} {t("rules")}
          </span>
        </div>
        <div className="info-card-desc">
          {t("bypassListDesc") ||
            "Websites in this list will bypass the VPN connection while Veloce VPN is active."}
        </div>
      </div>

      <div className="field-label">{t("domainName")}</div>
      <form onSubmit={handleAddDomain} className="input-group" style={{ marginBottom: 0 }}>
        <input
          type="text"
          className={`text-input${domainError ? " input-error" : ""}`}
          placeholder={t("domainPlaceholder") || "bank.local or internal.net"}
          value={domainInput}
          onChange={(e) => {
            setDomainInput(e.target.value);
            setDomainError("");
          }}
        />
        <button type="submit" className="add-btn">
          <PlusIcon />
          {t("add")}
        </button>
      </form>

      {domainError && <div className="field-error">{domainError}</div>}

      <div className="bypass-panel">
        {safeDomainsList.length === 0 ? (
          <div className="empty-state">
            <span className="empty-icon">
              <GlobeIcon />
            </span>
            <div className="empty-title">{t("noDomainsAdded")}</div>
            <div className="empty-sub">{t("noDomainsDesc")}</div>
          </div>
        ) : (
          safeDomainsList.map((domain) => (
            <div key={domain} className="domain-item">
              <span>{domain}</span>
              <button
                type="button"
                className="del-btn"
                onClick={() => handleRemoveDomain(domain)}
                title="Remove"
              >
                <XIcon />
              </button>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
