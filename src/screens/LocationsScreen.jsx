import { useEffect, useMemo, useState } from "react";
import { api } from "../api.js";
import Flag from "../components/Flag.jsx";
import PingBadge from "../components/PingBadge.jsx";
import { useI18n } from "../i18n.jsx";
import { ensureBackendReady, measureProxyPing } from "../platform.js";
import {
  BackIcon,
  BoltIcon,
  PinIcon,
  SearchIcon,
  StarIcon,
  ChevronRightIcon,
  ChevronDownIcon,
} from "../components/icons.jsx";

// انوم تب‌های برنامه معادل نسخه فلاتر
const LOCATION_TABS = {
  LOCATIONS: "locations",
  FAVORITE: "favorite",
  RECENT: "recent",
};

// تابع اندازه‌گیری پینگ — دسکتاپ از Rust/Tauri و افزونه از نیتیو-هاست
async function measureLocationPing(rawHost, port = 443) {
  if (!rawHost) return { ping: null, unreachable: true };

  try {
    const latency = await measureProxyPing(rawHost, port);
    return { ping: latency, unreachable: false };
  } catch (err) {
    console.error(`Ping failed for ${rawHost}:`, err);
    return { ping: null, unreachable: true };
  }
}

function pingDotClass(loc) {
  if (loc.ping == null || loc.unreachable) return "";
  if (loc.ping < 1100) return "good";
  if (loc.ping < 2500) return "medium";
  return "";
}

export default function LocationsScreen({ vpn, onBack, showToast }) {
  const { t } = useI18n();

  // Stateهای مربوط به UI و کنترل داده‌ها
  const [activeTab, setActiveTab] = useState(LOCATION_TABS.LOCATIONS);
  const [allLocations, setAllLocations] = useState([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState(false);
  const [search, setSearch] = useState("");
  const [openCountry, setOpenCountry] = useState(null);
  const [testingIds, setTestingIds] = useState(new Set());
  const [isTestingBatch, setIsTestingBatch] = useState(false);

  // شناسه سرور فعال فعلی در VPN
  const selectedLocId =
    vpn?.selectedLocation?.loc?.id ||
    vpn?.selectedMeta?.id ||
    vpn?.selectedLocation?.id;

  // لیست علاقه‌مندی‌ها و اخیرها از کنترلر VPN (pinned تا هویت آرایه برای
  // وابستگی useMemo پایین صفحه ثابت بماند)
  const favorites = useMemo(
    () => vpn?.favorites || vpn?.favoriteIds || [],
    [vpn?.favorites, vpn?.favoriteIds],
  );
  const recents = useMemo(
    () => vpn?.recents || vpn?.recentLocations || [],
    [vpn?.recents, vpn?.recentLocations],
  );

  useEffect(() => {
    loadLocations();
    // عمداً فقط در mount لود می‌شود؛ رفرش دستی با loadLocations صدا زده می‌شود
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // دریافت اطلاعات لوکیشن‌ها — از هستهٔ Rust (fetch استاتیک + کش آفلاین)
  async function loadLocations() {
    setLoading(true);
    setLoadError(false);
    try {
      await ensureBackendReady();
      const res = await api.getLocations();
      // شکل جدید: {countries: [...], count, stale} (بازگشت به سازگاری با {data})
      const rawLocations = res?.countries || res?.data || res || [];
      if (res?.stale) {
        showToast("Offline — showing the last saved list", "error", 4000);
      }

      // پاک‌سازی دیتای اولیه: اگر پینگ ندارد، unreachable را false می‌کنیم تا در حالت "تست نشده" قرار بگیرند
      const sanitizedLocations = rawLocations.map((country) => ({
        ...country,
        locations: (country.locations || []).map((loc) => ({
          ...loc,
          ping: typeof loc.ping === "number" && loc.ping > 0 ? loc.ping : null,
          unreachable: typeof loc.ping === "number" && loc.ping > 0 ? false : false,
        })),
      }));

      setAllLocations(sanitizedLocations);
      setLoading(false);
    } catch (err) {
      console.error("Failed to fetch locations:", err);
      setLoadError(true);
      setLoading(false);
    }
  }

  // پینگ دسته‌جمعی و موازی تمام سرورها via Tauri Invoke
  async function testAllPings(locationsList = allLocations) {
    if (isTestingBatch || locationsList.length === 0) return;
    setIsTestingBatch(true);

    const allLocs = locationsList.flatMap((c) => c.locations || []);
    setTestingIds(new Set(allLocs.map((l) => l.id)));

    const updatedLocations = JSON.parse(JSON.stringify(locationsList));
    const concurrency = 3; // تعداد تست‌های همزمان

    const itemsToPing = [];
    updatedLocations.forEach((country) => {
      (country.locations || []).forEach((loc) => {
        itemsToPing.push(loc);
      });
    });

    for (let i = 0; i < itemsToPing.length; i += concurrency) {
      const chunk = itemsToPing.slice(i, i + concurrency);
      await Promise.all(
        chunk.map(async (loc) => {
          const host = loc.address || loc.ip;
          const res = await measureLocationPing(host, loc.port || 443);
          loc.ping = res.ping;
          loc.unreachable = res.unreachable;

          setTestingIds((prev) => {
            const next = new Set(prev);
            next.delete(loc.id);
            return next;
          });
        }),
      );
      setAllLocations([...updatedLocations]);
    }

    setTestingIds(new Set());
    setIsTestingBatch(false);
    if (showToast)
      showToast(
        t("pingUpdated") || "Ping updated for all locations",
        "success",
      );
  }

  // تست پینگ تکی یک سرور خاص via Tauri Invoke
  async function testSinglePing(loc) {
    if (testingIds.has(loc.id)) return;

    setTestingIds((prev) => new Set(prev).add(loc.id));
    const host = loc.address || loc.ip;
    const res = await measureLocationPing(host, loc.port || 443);

    setAllLocations((prev) =>
      prev.map((country) => ({
        ...country,
        locations: (country.locations || []).map((l) =>
          l.id === loc.id
            ? { ...l, ping: res.ping, unreachable: res.unreachable }
            : l,
        ),
      })),
    );

    setTestingIds((prev) => {
      const next = new Set(prev);
      next.delete(loc.id);
      return next;
    });
  }

  // انتخاب سرور و بازگشت
  function handleSelect(country, loc) {
    if (loc.unreachable || loc.ping == null) {
      if (showToast)
        showToast("Last test timed out — connecting anyway", "info");
    }
    if (vpn && typeof vpn.selectLocation === "function") {
      vpn.selectLocation(country, loc);
    }
    if (onBack) onBack();
  }

  // محاسبه سریع‌ترین/بهترین سرور موجود (Optimal)
  const optimal = useMemo(() => {
    let best = null;
    for (const country of allLocations) {
      for (const loc of country.locations || []) {
        if (loc.unreachable || loc.ping == null) continue;
        if (!best || loc.ping < best.loc.ping) best = { country, loc };
      }
    }
    return best;
  }, [allLocations]);

  function handleOptimalSelect() {
    if (optimal) {
      handleSelect(optimal.country, optimal.loc);
    } else if (
      allLocations.length > 0 &&
      allLocations[0].locations?.length > 0
    ) {
      handleSelect(allLocations[0], allLocations[0].locations[0]);
    } else if (showToast) {
      showToast("No reachable server found — try refreshing ping", "error");
    }
  }

  // فیلتر جستجو
  const filteredGroups = useMemo(() => {
    if (!search.trim()) return allLocations;
    const q = search.toLowerCase();
    return allLocations
      .map((country) => {
        const countryName = (
          country.country_name ||
          country.countryName ||
          ""
        ).toLowerCase();
        const nameMatch = countryName.includes(q);
        const locs = (country.locations || []).filter(
          (loc) => nameMatch || (loc.city || "").toLowerCase().includes(q),
        );
        if (!locs.length) return null;
        return { ...country, locations: locs, locations_count: locs.length };
      })
      .filter(Boolean);
  }, [allLocations, search]);

  // لیست سرورهای نشان‌شده (Favorite)
  const favoriteItems = useMemo(() => {
    const list = [];
    for (const country of allLocations) {
      for (const loc of country.locations || []) {
        if (favorites.includes(loc.id)) {
          list.push({ country, loc });
        }
      }
    }
    return list;
  }, [allLocations, favorites]);

  // بج وضعیت فعال — فقط برای سرور انتخاب‌شدهٔ فعلی
  const renderActiveBadge = () => (
    <span className="active-badge">{t("active")}</span>
  );

  // رندر هر سطر شهر / سرور
  const renderLocationTile = (country, loc, inAccordion = false) => {
    const isSelected = selectedLocId === loc.id;
    const isFav = favorites.includes(loc.id);
    const isTesting = testingIds.has(loc.id);
    const countryCode = country?.country_code || country?.countryCode;

    return (
      <div
        key={loc.id}
        className={`city-item ${isSelected ? "selected" : ""}`}
        onClick={() => handleSelect(country, loc)}
      >
        <div className="city-left">
          {!inAccordion && <Flag countryCode={countryCode} />}
          <span className={`city-dot ${pingDotClass(loc)}`} />
          <span className="city-name">
            {loc.city}
            {isSelected && renderActiveBadge()}
          </span>
        </div>

        <div
          className="city-item-right"
          onClick={(e) => e.stopPropagation()}
        >
          {isTesting ? (
            <span className="spinner" />
          ) : loc.unreachable ? (
            <span
              className="timeout-text"
              onClick={(e) => {
                e.stopPropagation();
                testSinglePing(loc);
              }}
              title={t("testPing")}
            >
              {t("timeout")}
            </span>
          ) : loc.ping != null ? (
            <PingBadge ms={loc.ping} unreachable={false} />
          ) : (
            <button
              type="button"
              className="test-ping-btn"
              title={t("testPing")}
              onClick={(e) => {
                e.stopPropagation();
                testSinglePing(loc);
              }}
            >
              <BoltIcon />
            </button>
          )}

          <button
            type="button"
            className={`fav-star ${isFav ? "active" : ""}`}
            title={t("favorite")}
            onClick={(e) => {
              e.stopPropagation();
              if (vpn && typeof vpn.toggleFavorite === "function") {
                vpn.toggleFavorite(loc.id);
              }
            }}
          >
            <StarIcon filled={isFav} />
          </button>
        </div>
      </div>
    );
  };

  const renderEmpty = (titleKey, subKey) => (
    <div className="empty-state">
      <span className="empty-icon">
        <PinIcon />
      </span>
      <div className="empty-title">{t(titleKey)}</div>
      {subKey && <div className="empty-sub">{t(subKey)}</div>}
    </div>
  );

  return (
    <div className="screen">
      {/* هدر: بازگشت | عنوان وسط | تست پینگ همه */}
      <div className="header-sub">
        <button type="button" className="square-btn" onClick={onBack} title={t("back")}>
          <BackIcon className="flip-rtl" />
        </button>
        <div className="header-title">
          <PinIcon />
          {t("locations")}
        </div>
        <button
          type="button"
          className={`square-btn amber ${isTestingBatch ? "spinning" : ""}`}
          title={t("testPing")}
          disabled={isTestingBatch || allLocations.length === 0}
          onClick={() => testAllPings()}
        >
          <BoltIcon />
        </button>
      </div>

      {/* تب‌های سه‌گانه */}
      <div className="tabs-bar">
        {[
          { id: LOCATION_TABS.LOCATIONS, label: t("locations") },
          { id: LOCATION_TABS.FAVORITE, label: t("favorite") },
          { id: LOCATION_TABS.RECENT, label: t("recent") },
        ].map((tab) => (
          <button
            key={tab.id}
            type="button"
            className={`tab-btn ${activeTab === tab.id ? "active" : ""}`}
            onClick={() => setActiveTab(tab.id)}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {/* باکس جستجو (تنها در تب لوکیشن‌ها) */}
      {activeTab === LOCATION_TABS.LOCATIONS && (
        <div className="search-wrap">
          <span className="search-icon">
            <SearchIcon />
          </span>
          <input
            type="text"
            className="search-input"
            placeholder={t("searchPlaceholder")}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </div>
      )}

      <div className="scroll-list">
        {loading && <div className="empty-msg">Loading locations...</div>}

        {!loading && loadError && (
          <div className="empty-msg error">
            Failed to load locations. <br /> Is the backend running?
          </div>
        )}

        {!loading && !loadError && (
          <>
            {/* تب اول: لوکیشن‌ها */}
            {activeTab === LOCATION_TABS.LOCATIONS && (
              <>
                <button
                  type="button"
                  className="optimal-card"
                  onClick={handleOptimalSelect}
                >
                  <span className="card-info">
                    <span className="optimal-icon">
                      <BoltIcon />
                    </span>
                    <span>
                      <span className="location-name" style={{ display: "block" }}>
                        {t("optimalLocation")}
                        {optimal && selectedLocId === optimal.loc.id && renderActiveBadge()}
                      </span>
                      <span className="sub-text" style={{ display: "block" }}>
                        {optimal
                          ? `${optimal.country.country_name || optimal.country.countryName} — ${optimal.loc.city}`
                          : t("fastestServer")}
                      </span>
                    </span>
                  </span>
                  <span className="optimal-right">
                    {optimal && (
                      <PingBadge ms={optimal.loc.ping} unreachable={false} />
                    )}
                    <span className="chev-icon chev">
                      <ChevronRightIcon />
                    </span>
                  </span>
                </button>

                {filteredGroups.length === 0 &&
                  renderEmpty("noResults")}

                {filteredGroups.map((country) => {
                  const countryCode =
                    country.country_code || country.countryCode;
                  const countryName =
                    country.country_name || country.countryName;
                  const isOpen = openCountry === countryCode;
                  const hasActiveServer = (country.locations || []).some(
                    (l) => l.id === selectedLocId,
                  );
                  const pings = (country.locations || [])
                    .map((l) => l.ping)
                    .filter((p) => p != null);
                  const bestPing = pings.length ? Math.min(...pings) : null;
                  const count = country.locations?.length || 0;

                  return (
                    <div
                      key={countryCode}
                      className={`country-group ${isOpen ? "open" : ""}`}
                    >
                      <div
                        className="country-header"
                        onClick={() =>
                          setOpenCountry(isOpen ? null : countryCode)
                        }
                      >
                        <div className="card-info">
                          <Flag countryCode={countryCode} />
                          <div>
                            <div className="location-name">
                              {countryName}
                              {hasActiveServer && renderActiveBadge()}
                            </div>
                            <div className="sub-text">
                              {count} {count === 1 ? t("location") : t("locations")}
                            </div>
                          </div>
                        </div>
                        <div className="country-right">
                          {bestPing != null && (
                            <PingBadge ms={bestPing} unreachable={false} />
                          )}
                          <span className="arrow-icon">
                            <ChevronDownIcon />
                          </span>
                        </div>
                      </div>

                      {isOpen && (
                        <div className="cities-container">
                          {(country.locations || []).map((loc) =>
                            renderLocationTile(country, loc, true),
                          )}
                        </div>
                      )}
                    </div>
                  );
                })}
              </>
            )}

            {/* تب دوم: علاقه‌مندی‌ها */}
            {activeTab === LOCATION_TABS.FAVORITE && (
              <>
                {favoriteItems.length === 0 ? (
                  renderEmpty("noFavorites")
                ) : (
                  <div className="country-group">
                    {favoriteItems.map(({ country, loc }) =>
                      renderLocationTile(country, loc),
                    )}
                  </div>
                )}
              </>
            )}

            {/* تب سوم: اخیرها */}
            {activeTab === LOCATION_TABS.RECENT && (
              <>
                {recents.length === 0 ? (
                  renderEmpty("noRecents")
                ) : (
                  <div className="country-group">
                  {recents.map((r) => {
                    let matchedCountry = null;
                    let matchedLoc = null;

                    for (const country of allLocations) {
                      const found = (country.locations || []).find(
                        (l) => l.id === r.id,
                      );
                      if (found) {
                        matchedCountry = country;
                        matchedLoc = found;
                        break;
                      }
                    }

                    if (!matchedLoc) {
                      matchedCountry = {
                        country_name: r.country,
                        country_code: r.countryCode || r.country_code,
                      };
                      matchedLoc = {
                        id: r.id,
                        city: r.city,
                        ping: r.ping,
                        unreachable: r.unreachable,
                      };
                    }

                    return renderLocationTile(matchedCountry, matchedLoc);
                  })}
                  </div>
                )}
              </>
            )}
          </>
        )}
      </div>
    </div>
  );
}
