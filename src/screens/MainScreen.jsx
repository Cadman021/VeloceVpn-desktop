import PowerButton from "../components/PowerButton.jsx";
import AdblockToggle from "../components/AdblockToggle.jsx";
import LocationCard from "../components/LocationCard.jsx";
import SpeedMeter from "../components/SpeedMeter.jsx";
import { MenuIcon, ListIcon } from "../components/icons.jsx";
import { useI18n } from "../i18n.jsx";

export default function MainScreen({ vpn, onOpenLocations, onOpenBypass, onOpenSettings }) {
  const { t } = useI18n();
  const isActiveConnection = vpn.isConnected || vpn.isReconnecting;

  return (
    <div className="screen">
      <div className="header">
        <button className="header-icon-btn" onClick={onOpenSettings} title={t("settings")}>
          <MenuIcon />
        </button>
        <button className="icon-btn" onClick={onOpenBypass}>
          <ListIcon />
          {t("bypassList")}
        </button>
      </div>

      <div className="brand-title-hero">{t("appTitle")}</div>

      <PowerButton
        isConnected={vpn.isConnected}
        isReconnecting={vpn.isReconnecting}
        isTransitioning={vpn.isTransitioning}
        statusText={vpn.statusText}
        elapsed={vpn.elapsed}
        onClick={vpn.togglePower}
      />

      <SpeedMeter active={isActiveConnection} />

      <AdblockToggle
        checked={vpn.adblockOn}
        available={vpn.adblockAvailable}
        onChange={vpn.toggleAdblock}
      />

      <LocationCard meta={vpn.selectedMeta} realIp={vpn.realIp} onClick={onOpenLocations} />
    </div>
  );
}
