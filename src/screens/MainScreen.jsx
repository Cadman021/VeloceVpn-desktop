import PowerButton from "../components/PowerButton.jsx";
import AdblockToggle from "../components/AdblockToggle.jsx";
import LocationCard from "../components/LocationCard.jsx";
import SpeedMeter from "../components/SpeedMeter.jsx";
import { SlidersIcon, ListIcon } from "../components/icons.jsx";
import { useI18n } from "../i18n.jsx";

export default function MainScreen({ vpn, onOpenLocations, onOpenBypass, onOpenSettings }) {
  const { t } = useI18n();
  const isActiveConnection = vpn.isConnected || vpn.isReconnecting;
  const bypassCount = (vpn.bypassDomains || []).filter(
    (d) => d !== "localhost" && d !== "127.0.0.1",
  ).length;

  return (
    <div className="screen screen-scroll">
      <div className="header">
        <button
          type="button"
          className="square-btn"
          onClick={onOpenSettings}
          title={t("settings")}
        >
          <SlidersIcon />
        </button>
        <button type="button" className="pill-btn" onClick={onOpenBypass}>
          <ListIcon />
          {t("bypassList")}
        </button>
      </div>

      <PowerButton
        isConnected={vpn.isConnected}
        isReconnecting={vpn.isReconnecting}
        isTransitioning={vpn.isTransitioning}
        statusText={vpn.statusText}
        elapsed={vpn.elapsed}
        protocol={vpn.selectedMeta?.protocol}
        onClick={vpn.togglePower}
      />

      <SpeedMeter active={isActiveConnection} />

      <div className="home-cards">
        <AdblockToggle
          checked={vpn.adblockOn}
          available={vpn.adblockAvailable}
          onChange={vpn.toggleAdblock}
        />
        <button type="button" className="mini-card" onClick={onOpenBypass}>
          <div className="mini-card-top">
            <span className="mini-card-icon coral">
              <ListIcon />
            </span>
            <span className="mini-card-count">
              {bypassCount} {t("rules")}
            </span>
          </div>
          <span className="mini-card-title">{t("bypassList")}</span>
          <span className="mini-card-sub">{t("manageDomains")}</span>
        </button>
      </div>

      <div className="home-spacer" />
      <LocationCard
        meta={vpn.selectedMeta}
        realIp={vpn.realIp}
        isConnected={vpn.isConnected && !vpn.isReconnecting}
        onClick={onOpenLocations}
      />
    </div>
  );
}
