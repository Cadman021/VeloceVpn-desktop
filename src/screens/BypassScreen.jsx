import { useState } from "react";
import { useI18n } from "../i18n.jsx";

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
      <div className="header">
        <div className="back-btn" onClick={onBack}>❮</div>
        <div className="brand-title">{t("bypassList")}</div>
        <div />
      </div>

      <div className="info-box" style={{ margin: "0 16px 12px" }}>
        <strong>{t("bypassList")}</strong>
        <br />
        {t("bypassListDesc") ||
          "Websites in this list will bypass the VPN connection while Veloce VPN is active."}
      </div>

      <div className="scroll-list" style={{ flex: 1, padding: "0 16px 12px" }}>
        <form onSubmit={handleAddDomain} style={{ display: "flex", gap: 8, marginBottom: 8 }}>
          <input
            type="text"
            className="text-input"
            placeholder={t("domainPlaceholder") || "example.com"}
            value={domainInput}
            onChange={(e) => {
              setDomainInput(e.target.value);
              setDomainError("");
            }}
          />
          <button type="submit" className="add-btn">
            +
          </button>
        </form>

        {domainError && (
          <div style={{ color: "var(--danger)", fontSize: 12, marginBottom: 12 }}>
            {domainError}
          </div>
        )}

        {safeDomainsList.length === 0 ? (
          <div className="empty-msg">{t("noDomainsAdded") || "No domains added yet."}</div>
        ) : (
          safeDomainsList.map((domain) => (
            <div key={domain} className="list-item">
              <span>{domain}</span>
              <span className="del-btn" onClick={() => handleRemoveDomain(domain)}>
                ✕
              </span>
            </div>
          ))
        )}
      </div>
    </div>
  );
}