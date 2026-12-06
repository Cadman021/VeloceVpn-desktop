import { useEffect, useMemo, useState } from "react";
import { api } from "../api.js";
import Flag from "../components/Flag.jsx";
import PingBadge from "../components/PingBadge.jsx";
import { useI18n } from "../i18n.jsx";
import { ensureBackendReady, measureProxyPing } from "../platform.js";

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

  // بج وضعیت متصل/فعال
  const renderActiveBadge = () => (
    <span
      style={{
        fontSize: "10px",
        fontWeight: "bold",
        color: "#3b82f6",
        backgroundColor: "rgba(59, 130, 246, 0.15)",
        border: "1px solid rgba(59, 130, 246, 0.4)",
        borderRadius: "6px",
        padding: "2px 6px",
        marginRight: "6px",
        marginLeft: "6px",
      }}
    >
      {t("active") || "فعال"}
    </span>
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
        className="city-item"
        style={{
          paddingLeft: inAccordion ? "28px" : "16px",
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          paddingTop: "10px",
          paddingBottom: "10px",
          cursor: "pointer",
          borderBottom: "1px solid rgba(255, 255, 255, 0.05)",
        }}
        onClick={() => handleSelect(country, loc)}
      >
        <div style={{ display: "flex", alignItems: "center", gap: "10px" }}>
          <Flag countryCode={countryCode} />
          <span
            className="city-name"
            style={{
              fontWeight: isSelected ? "bold" : "normal",
              color: isSelected ? "#3b82f6" : "inherit",
              fontSize: "13px",
            }}
          >
            {loc.city}
          </span>
          {isSelected && renderActiveBadge()}
        </div>

        {/* ── بخش ۴ حالته سمت راست ── */}
        <div
          className="city-item-right"
          style={{ display: "flex", alignItems: "center", gap: "8px" }}
          onClick={(e) => e.stopPropagation()}
        >
          {/* حالت ۱: در حال انجام تست پینگ */}
          {isTesting ? (
            <span className="spinner" style={{ width: 14, height: 14 }} />
          ) : 
          /* حالت ۲: غیرقابل دسترس (Timeout) - کلیک روی آن تست مجدد اجرا می‌کند */
          loc.unreachable ? (
            <span
              style={{ color: "#ef4444", fontSize: "11px", fontWeight: "600", cursor: "pointer" }}
              onClick={(e) => {
                e.stopPropagation();
                testSinglePing(loc);
              }}
              title="کلیک برای تست مجدد"
            >
              {t("timeout") || "Timeout"}
            </span>
          ) : 
          /* حالت ۳: دارای پینگ (غیرقابل کلیک) */
          loc.ping != null ? (
            <PingBadge ms={loc.ping} unreachable={false} />
          ) : (
            /* حالت ۴: هنوز تست نشده (آیکون ⚡ قابل کلیک) */
            <button
              title={t("testPing") || "تست پینگ"}
              style={{
                background: "rgba(255, 255, 255, 0.06)",
                border: "1px solid rgba(255, 255, 255, 0.12)",
                borderRadius: "6px",
                cursor: "pointer",
                fontSize: "13px",
                padding: "2px 6px",
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
              }}
              onClick={(e) => {
                e.stopPropagation();
                testSinglePing(loc);
              }}
            >
              ⚡
            </button>
          )}

          {/* دکمه ستاره علاقه‌مندی‌ها */}
          <span
            className={`fav-star ${isFav ? "active" : ""}`}
            style={{
              cursor: "pointer",
              fontSize: "18px",
              color: isFav ? "#f59e0b" : "#6b7280",
              marginLeft: "4px",
            }}
            onClick={(e) => {
              e.stopPropagation();
              if (vpn && typeof vpn.toggleFavorite === "function") {
                vpn.toggleFavorite(loc.id);
              }
            }}
          >
            {isFav ? "★" : "☆"}
          </span>
        </div>
      </div>
    );
  };

  return (
    <div className="screen">
      {/* ── هدر بالا ── */}
      <div
        className="header"
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
        }}
      >
        <div
          className="back-btn"
          onClick={onBack}
          style={{ cursor: "pointer", fontSize: "18px" }}
        >
          ❮
        </div>
        <div
          className="brand-title"
          style={{ fontWeight: "bold", fontSize: "16px" }}
        >
          🌐 {t("locations") || "لوکیشن‌ها"}
        </div>
        <button
          className={`icon-btn ${isTestingBatch ? "spinning" : ""}`}
          title="Test ping for all locations"
          disabled={isTestingBatch || allLocations.length === 0}
          onClick={() => testAllPings()}
          style={{
            background: "none",
            border: "none",
            cursor: "pointer",
            fontSize: "18px",
            color: "#3b82f6",
          }}
        >
          ⚡
        </button>
      </div>

      {/* ── تب‌های سه‌گانه ── */}
      <div
        style={{
          display: "flex",
          backgroundColor: "rgba(255, 255, 255, 0.05)",
          borderRadius: "20px",
          padding: "4px",
          margin: "10px 0",
        }}
      >
        {[
          { id: LOCATION_TABS.LOCATIONS, label: t("locations") || "لوکیشن‌ها" },
          {
            id: LOCATION_TABS.FAVORITE,
            label: t("favorite") || "علاقه‌مندی‌ها",
          },
          { id: LOCATION_TABS.RECENT, label: t("recent") || "اخیر" },
        ].map((tab) => (
          <button
            key={tab.id}
            onClick={() => setActiveTab(tab.id)}
            style={{
              flex: 1,
              padding: "8px 0",
              borderRadius: "16px",
              border: "none",
              cursor: "pointer",
              backgroundColor:
                activeTab === tab.id
                  ? "rgba(255, 255, 255, 0.15)"
                  : "transparent",
              color: activeTab === tab.id ? "#fff" : "#9aa0a6",
              fontWeight: activeTab === tab.id ? "bold" : "normal",
              fontSize: "13px",
            }}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {/* ── باکس جستجو (تنها در تب لوکیشن‌ها) ── */}
      {activeTab === LOCATION_TABS.LOCATIONS && (
        <div className="input-group" style={{ marginBottom: 10 }}>
          <input
            type="text"
            className="search-input"
            style={{ marginBottom: 0, width: "100%" }}
            placeholder={t("searchPlaceholder") || "جستجو..."}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </div>
      )}

      {/* ── محتوای اصلی تب‌ها ── */}
      <div className="scroll-list" style={{ overflowY: "auto", flex: 1 }}>
        {loading && <div className="empty-msg">Loading locations...</div>}

        {!loading && loadError && (
          <div className="empty-msg" style={{ color: "#ef4444" }}>
            Failed to load locations. <br /> Is the backend running?
          </div>
        )}

        {!loading && !loadError && (
          <>
            {/* ── تب اول: لوکیشن‌ها ── */}
            {activeTab === LOCATION_TABS.LOCATIONS && (
              <>
                {/* کارت سرور بهینه (Optimal) */}
                <div
                  className="card-box"
                  style={{
                    marginTop: 0,
                    marginBottom: 10,
                    cursor: "pointer",
                    border:
                      optimal && selectedLocId === optimal.loc.id
                        ? "1px solid #3b82f6"
                        : undefined,
                  }}
                  onClick={handleOptimalSelect}
                >
                  <div
                    className="card-row"
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                    }}
                  >
                    <div
                      className="card-info"
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: "10px",
                      }}
                    >
                      <div style={{ fontSize: 20 }}>⚡</div>
                      <div>
                        <div
                          className="location-name"
                          style={{ fontWeight: "bold", fontSize: "14px" }}
                        >
                          {t("optimalLocation") || "بهترین لوکیشن"}
                          {optimal &&
                            selectedLocId === optimal.loc.id &&
                            renderActiveBadge()}
                        </div>
                        <div
                          className="sub-text"
                          style={{ fontSize: "11px", color: "#9aa0a6" }}
                        >
                          {optimal
                            ? `${optimal.country.country_name || optimal.country.countryName} — ${optimal.loc.city} (${optimal.loc.ping} ms)`
                            : t("fastestServer") || "اتصال به سریع‌ترین سرور"}
                        </div>
                      </div>
                    </div>
                    <div style={{ color: "#9aa0a6" }}>❯</div>
                  </div>
                </div>

                {/* لیست کشورها و آکاردئون سرورها */}
                {filteredGroups.length === 0 && (
                  <div className="empty-msg">
                    {t("noResults") || "نتیجه‌ای یافت نشد"}
                  </div>
                )}

                {filteredGroups.map((country) => {
                  const countryCode =
                    country.country_code || country.countryCode;
                  const countryName =
                    country.country_name || country.countryName;
                  const isOpen = openCountry === countryCode;
                  const hasActiveServer = (country.locations || []).some(
                    (l) => l.id === selectedLocId,
                  );

                  return (
                    <div
                      key={countryCode}
                      className={`country-group ${isOpen ? "open" : ""}`}
                      style={{ marginBottom: "8px" }}
                    >
                      <div
                        className="country-header"
                        onClick={() =>
                          setOpenCountry(isOpen ? null : countryCode)
                        }
                        style={{
                          display: "flex",
                          alignItems: "center",
                          justifyContent: "space-between",
                          padding: "10px 14px",
                          cursor: "pointer",
                          backgroundColor: "rgba(255, 255, 255, 0.03)",
                          borderRadius: "12px",
                        }}
                      >
                        <div
                          className="card-info"
                          style={{
                            display: "flex",
                            alignItems: "center",
                            gap: "10px",
                          }}
                        >
                          <Flag countryCode={countryCode} />
                          <div>
                            <div
                              className="location-name"
                              style={{ fontWeight: "600", fontSize: "14px" }}
                            >
                              {countryName}
                              {hasActiveServer &&
                                !isOpen &&
                                renderActiveBadge()}
                            </div>
                            <div
                              className="sub-text"
                              style={{ fontSize: "11px", color: "#9aa0a6" }}
                            >
          {(country.locations?.length || 0).toFixed(0)} {t("locationsCount")}
                            </div>
                          </div>
                        </div>
                        <div className="arrow-icon">{isOpen ? "▲" : "▼"}</div>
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

            {/* ── تب دوم: علاقه‌مندی‌ها (Favorite) ── */}
            {activeTab === LOCATION_TABS.FAVORITE && (
              <>
                {favoriteItems.length === 0 ? (
                  <div className="empty-msg">
                    {t("noFavorites") || "هیچ لوکیشن علاقه‌مندی وجود ندارد"}
                  </div>
                ) : (
                  favoriteItems.map(({ country, loc }) =>
                    renderLocationTile(country, loc),
                  )
                )}
              </>
            )}

            {/* ── تب سوم: اخیرها (Recent) ── */}
            {activeTab === LOCATION_TABS.RECENT && (
              <>
                {recents.length === 0 ? (
                  <div className="empty-msg">
                    {t("noRecents") || "تاریخچه‌ای یافت نشد"}
                  </div>
                ) : (
                  recents.map((r) => {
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
                  })
                )}
              </>
            )}
          </>
        )}
      </div>
    </div>
  );
}
