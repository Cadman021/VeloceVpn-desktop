import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../api.js";
import {
  storageGet,
  storageSet,
  enableSystemProxy,
  disableSystemProxy,
  getSystemProxyState,
  ensureBackendReady,
} from "../platform.js";

// پورت SOCKS دیگر ثابت فرض نمی‌شود؛ Rust در لحظهٔ connect پورت آزاد
// انتخاب می‌کند و همان را برمی‌گرداند.

const MAX_RECENTS = 10;
const HEALTH_CHECK_INTERVAL_MS = 10000;

export function useVpnConnection({ showToast }) {
  const [isConnected, setIsConnected] = useState(false);
  const [isReconnecting, setIsReconnecting] = useState(false);
  const [isTransitioning, setIsTransitioning] = useState(false);
  const [statusText, setStatusText] = useState("Disconnected");
  const [elapsed, setElapsed] = useState(""); // "mm:ss"
  const [realIp, setRealIp] = useState(null); // null = loading

  const [selectedConfigId, setSelectedConfigId] = useState("");
  const [selectedMeta, setSelectedMeta] = useState(null); // {id, country, city, countryCode}

  const [bypassDomains, setBypassDomains] = useState(["localhost", "127.0.0.1"]);
  const [recents, setRecents] = useState([]);
  const [favorites, setFavorites] = useState([]);

  const [adblockOn, setAdblockOn] = useState(false);
  const [adblockAvailable, setAdblockAvailable] = useState(true);

  // مقادیری که باید بین رندرها زنده بمونن ولی نباید باعث re-render بشن
  const connectedAtRef = useRef(null);
  const timerIntervalRef = useRef(null);
  const healthIntervalRef = useRef(null);
  const isTransitioningRef = useRef(false); // آینه‌ی state، برای استفاده داخل interval callback
  const isReconnectingRef = useRef(false);
  const selectedConfigIdRef = useRef("");
  const bypassDomainsRef = useRef(bypassDomains);
  const adblockOnRef = useRef(false);
  const adblockAvailableRef = useRef(true);

  useEffect(() => { isTransitioningRef.current = isTransitioning; }, [isTransitioning]);
  useEffect(() => { isReconnectingRef.current = isReconnecting; }, [isReconnecting]);
  useEffect(() => { selectedConfigIdRef.current = selectedConfigId; }, [selectedConfigId]);
  useEffect(() => { bypassDomainsRef.current = bypassDomains; }, [bypassDomains]);
  useEffect(() => { adblockOnRef.current = adblockOn; }, [adblockOn]);
  useEffect(() => { adblockAvailableRef.current = adblockAvailable; }, [adblockAvailable]);

  // ── Timer ────────────────────────────────────────────────────────────
  const startTimer = useCallback((fromTimestamp) => {
    connectedAtRef.current = fromTimestamp ?? Date.now();
    clearInterval(timerIntervalRef.current);
    timerIntervalRef.current = setInterval(() => {
      const s = Math.floor((Date.now() - connectedAtRef.current) / 1000);
      const mm = String(Math.floor(s / 60)).padStart(2, "0");
      const ss = String(s % 60).padStart(2, "0");
      setElapsed(`${mm}:${ss}`);
    }, 1000);
  }, []);

  const stopTimer = useCallback(() => {
    clearInterval(timerIntervalRef.current);
    setElapsed("");
    connectedAtRef.current = null;
  }, []);

  // ── IP ───────────────────────────────────────────────────────────────
  const fetchRealIP = useCallback(async () => {
    setRealIp(null);
    const ip = await api.fetchRealIp();
    setRealIp(ip);
  }, []);

  // ── UI sync ──────────────────────────────────────────────────────────
  const updateConnected = useCallback((connected) => {
    setIsConnected(connected);
    setIsReconnecting(false);
    setStatusText(connected ? "Connected" : "Disconnected");
    storageSet({
      isConnected: connected,
      connectedAt: connected ? (connectedAtRef.current ?? Date.now()) : null,
    });
  }, []);

  // ── Health check / auto-reconnect ───────────────────────────────────
  const stopHealthCheck = useCallback(() => {
    clearInterval(healthIntervalRef.current);
    healthIntervalRef.current = null;
  }, []);

  const attemptAutoReconnect = useCallback(async () => {
    if (!selectedConfigIdRef.current) return;
    try {
      await api.startProxy(selectedConfigIdRef.current, false);
      isReconnectingRef.current = false;
      setIsReconnecting(false);
      setStatusText("Connected");
      showToast("Reconnected", "success");
    } catch (err) {
      if (err?.message === "config_not_found") {
        handleLocationGone();
      }
      /* خطای گذرا: دور بعدی health-check دوباره امتحان می‌کند */
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [showToast]);

  const handleLocationGone = useCallback(() => {
    updateConnected(false);
    stopTimer();
    stopHealthCheck();
    showToast("This location is no longer available — pick another", "error", 3000);
    // مسئولیت ناوبری به صفحه‌ی لوکیشن‌ها روی App.jsx گذاشته شده (event زیر)
    window.dispatchEvent(new CustomEvent("veloce:location-gone"));
  }, [showToast, stopHealthCheck, stopTimer, updateConnected]);

  const startHealthCheck = useCallback(() => {
    stopHealthCheck();
    healthIntervalRef.current = setInterval(async () => {
      // وقتی کاربر داره دستی toggle/switch می‌کنه، health-check نباید
      // با یک false-positive وسط این کار دخالت کنه.
      if (isTransitioningRef.current) return;
      try {
        const data = await api.proxyStatus();
        if (!data.running) {
          if (!isReconnectingRef.current) {
            isReconnectingRef.current = true;
            setIsReconnecting(true);
            setStatusText("Reconnecting...");
            showToast("Connection lost — attempting to reconnect", "error");
            attemptAutoReconnect();
          }
        } else {
          if (isReconnectingRef.current) {
            isReconnectingRef.current = false;
            setIsReconnecting(false);
            setStatusText("Connected");
          }
          // sync مداوم toggle با وضعیت واقعی adblock روی پردازه‌ی در حال اجرا
          const actualAdblock = !!data.adblock;
          if (actualAdblock !== adblockOnRef.current) {
            adblockOnRef.current = actualAdblock;
            setAdblockOn(actualAdblock);
          }
        }
      } catch {
        if (!isReconnectingRef.current) {
          isReconnectingRef.current = true;
          setIsReconnecting(true);
          setStatusText("Reconnecting...");
          showToast("Connection lost — attempting to reconnect", "error");
          attemptAutoReconnect();
        }
      }
    }, HEALTH_CHECK_INTERVAL_MS);
  }, [attemptAutoReconnect, showToast, stopHealthCheck]);

  // ── Connect / Disconnect ────────────────────────────────────────────
  // برمی‌گردونه: true = وصل شد، false = شکست خورد (و UI رو خودش پاک‌سازی می‌کنه)
  const connect = useCallback(async () => {
    if (!selectedConfigIdRef.current) {
      showToast("Please select a location first", "error");
      return false;
    }

    setStatusText("Connecting...");

    // در معماری جدید بک‌اند محلی وجود ندارد؛ native host در افزونه
    // ممکن است هنوز بالا نیامده باشد.
    const backendReady = await ensureBackendReady();
    if (!backendReady) {
      setStatusText("Disconnected");
      showToast("Backend is offline", "error");
      return false;
    }

    const wantAdblock = adblockOnRef.current && adblockAvailableRef.current;

    try {
      // Rust کانفیگ را fetch + verify + سخت‌سازی می‌کند و xray را اجرا
      // می‌کند؛ پورت واقعی SOCKS برمی‌گردد (پورت کانفیگ اعتماد نمی‌شود).
      const started = await api.startProxy(selectedConfigIdRef.current, wantAdblock);
      const port = started?.port;
      if (!port) throw new Error("start_failed");

      if (started.adblock_used === false && wantAdblock) {
        setAdblockOn(false);
        showToast("AdBlock unavailable right now — connected without it", "error", 3000);
      }

      const reply = await enableSystemProxy(port, bypassDomainsRef.current, {
        configId: selectedConfigIdRef.current,
        adblock: !!started.adblock_used,
      });
      if (reply?.success === false) {
        showToast("Failed to enable proxy", "error");
        setStatusText("Disconnected");
        await api.stopProxy().catch(() => {});
        return false;
      }

      updateConnected(true);
      startTimer();
      startHealthCheck();
      setTimeout(fetchRealIP, 1200);
      return true;
    } catch (err) {
      setStatusText("Disconnected");
      const msg = String(err?.message || "");
      if (msg === "config_not_found") {
        handleLocationGone();
      } else if (msg.startsWith("config_signature_invalid")) {
        showToast("Config signature invalid — rejected for your safety", "error", 4000);
      } else if (msg.startsWith("config_fetch_failed")) {
        showToast("Could not reach the config service — check your internet", "error", 4000);
      } else if (msg.startsWith("xray_start_failed")) {
        showToast("Failed to start the tunnel engine", "error", 4000);
      } else {
        showToast("Backend is offline", "error");
      }
      // اگر xray بالا آمده ولی پروکسی خورده به خطا، تمیز ببند
      await api.stopProxy().catch(() => {});
      return false;
    }
  }, [fetchRealIP, handleLocationGone, showToast, startHealthCheck, startTimer, updateConnected]);

  const disconnect = useCallback(async (silentToast = false) => {
    await api.stopProxy();
    stopHealthCheck();
    const reply = await disableSystemProxy();
    if (reply?.success === false) {
      if (!silentToast) showToast("Failed to disable proxy", "error");
    } else {
      updateConnected(false);
      stopTimer();
      setTimeout(fetchRealIP, 800);
    }
  }, [fetchRealIP, showToast, stopHealthCheck, stopTimer, updateConnected]);

  const togglePower = useCallback(async () => {
    if (isTransitioningRef.current) return;
    setIsTransitioning(true);
    if (isConnected) {
      await disconnect();
    } else {
      await connect();
    }
    setIsTransitioning(false);
  }, [connect, disconnect, isConnected]);

  const toggleAdblock = useCallback(async (nextValue) => {
    setAdblockOn(nextValue);
    adblockOnRef.current = nextValue;
    storageSet({ adblockEnabled: nextValue });

    if (isConnected && selectedConfigIdRef.current) {
      if (isTransitioningRef.current) return;
      setIsTransitioning(true);
      const ok = await connect();
      if (!ok) await disconnect(true);
      setIsTransitioning(false);
    }
  }, [connect, disconnect, isConnected]);

  // ── سوییچ لوکیشن حین اتصال ───────────────────────────────────────────
  const switchLocationWhileConnected = useCallback(async (newId, meta) => {
    setIsTransitioning(true);
    setStatusText("Switching...");
    stopHealthCheck();
    await api.stopProxy();

    setSelectedConfigId(newId);
    setSelectedMeta({ id: newId, ...meta });
    selectedConfigIdRef.current = newId;
    storageSet({
      selectedConfigId: newId,
      countryName: meta.country,
      cityName: meta.city,
      countryCode: meta.countryCode,
      protocolName: meta.protocol || null,
    });

    try {
      const wantAdblock = adblockOnRef.current && adblockAvailableRef.current;
      const started = await api.startProxy(newId, wantAdblock);
      if (!started?.port) throw new Error("switch_failed");
      if (started.adblock_used === false && wantAdblock) {
        setAdblockOn(false);
        showToast("AdBlock unavailable — connected without it", "error", 3000);
      }

      const reply = await enableSystemProxy(started.port, bypassDomainsRef.current, {
        configId: newId,
        adblock: !!started.adblock_used,
      });
      setIsTransitioning(false);
      if (reply?.success === false) {
        showToast("Failed to switch location", "error");
        updateConnected(false);
        stopTimer();
      } else {
        updateConnected(true);
        startTimer();
        startHealthCheck();
        setTimeout(fetchRealIP, 1000);
        showToast(`Switched to ${meta.country} — ${meta.city}`, "success");
      }
    } catch {
      setIsTransitioning(false);
      updateConnected(false);
      stopTimer();
      showToast("Failed to switch location", "error");
    }
  }, [fetchRealIP, showToast, startHealthCheck, startTimer, stopHealthCheck, stopTimer, updateConnected]);

  // ── انتخاب لوکیشن (وصل نبودن یا وصل بودن) ────────────────────────────
  const selectLocation = useCallback((country, loc) => {
    const meta = {
      country: country.country_name,
      city: loc.city,
      countryCode: country.country_code,
      ping: typeof loc.ping === "number" && loc.ping > 0 ? loc.ping : undefined,
      protocol:
        typeof loc.protocol === "string" && loc.protocol.trim()
          ? loc.protocol.trim().toLowerCase()
          : undefined,
    };

    setRecents((prev) => {
      const next = [{ id: loc.id, ...meta }, ...prev.filter((r) => r.id !== loc.id)].slice(0, MAX_RECENTS);
      storageSet({ recents: next });
      return next;
    });

    if (isConnected || isReconnecting) {
      switchLocationWhileConnected(loc.id, meta);
      return;
    }

    setSelectedConfigId(loc.id);
    setSelectedMeta({ id: loc.id, ...meta });
    selectedConfigIdRef.current = loc.id;
    storageSet({
      selectedConfigId: loc.id,
      countryName: country.country_name,
      cityName: loc.city,
      countryCode: country.country_code,
      protocolName: meta.protocol || null,
    });
    showToast(`${country.country_name} — ${loc.city} selected`, "success");
  }, [isConnected, isReconnecting, showToast, switchLocationWhileConnected]);

  const toggleFavorite = useCallback((id) => {
    setFavorites((prev) => {
      const next = prev.includes(id) ? prev.filter((f) => f !== id) : [...prev, id];
      storageSet({ favorites: next });
      return next;
    });
  }, []);

  const addBypassDomain = useCallback((domain) => {
    setBypassDomains((prev) => {
      if (prev.includes(domain)) return prev;
      const next = [...prev, domain];
      storageSet({ bypassDomains: next });
      return next;
    });
  }, []);

  const removeBypassDomain = useCallback((domain) => {
    setBypassDomains((prev) => {
      const next = prev.filter((d) => d !== domain);
      storageSet({ bypassDomains: next });
      return next;
    });
  }, []);

  // ── بازیابی state اولیه از storage + sync با پروکسی واقعی ────────────
  useEffect(() => {
    (async () => {
      const stored = await storageGet([
        "bypassDomains", "isConnected", "connectedAt", "selectedConfigId",
        "countryName", "cityName", "countryCode", "protocolName",
        "recents", "favorites", "adblockEnabled",
      ]);

      if (stored.bypassDomains) setBypassDomains(stored.bypassDomains);
      if (stored.recents) setRecents(stored.recents);
      if (stored.favorites) setFavorites(stored.favorites);
      if (stored.adblockEnabled) {
        setAdblockOn(true);
        adblockOnRef.current = true;
      }

      if (stored.selectedConfigId) {
        setSelectedConfigId(stored.selectedConfigId);
        selectedConfigIdRef.current = stored.selectedConfigId;
        setSelectedMeta({
          id: stored.selectedConfigId,
          country: stored.countryName,
          city: stored.cityName,
          countryCode: stored.countryCode,
          protocol: stored.protocolName || undefined,
        });
      }

      const reply = await getSystemProxyState();
      const active = reply?.isActive ?? false;
      updateConnected(active);
      if (active) {
        if (stored.connectedAt) startTimer(stored.connectedAt);
        startHealthCheck();

        // منبع حقیقت برای وضعیت AdBlock، پردازه‌ی واقعیه، نه storage —
        // اگه دفعه‌ی قبل silently downgrade شده باشه، storage قدیمیه.
        try {
          const status = await api.proxyStatus();
          setAdblockOn(!!status.adblock);
          adblockOnRef.current = !!status.adblock;
        } catch {
          /* اگه بک‌اند در دسترس نبود، فعلاً همون مقدار storage می‌مونه */
        }
      }
      fetchRealIP();

      const available = await api.adblockAvailable();
      setAdblockAvailable(available);
      adblockAvailableRef.current = available;
      if (!available) {
        setAdblockOn(false);
        adblockOnRef.current = false;
      }
    })();

    return () => {
      clearInterval(timerIntervalRef.current);
      clearInterval(healthIntervalRef.current);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return {
    isConnected, isReconnecting, isTransitioning, statusText, elapsed, realIp,
    selectedConfigId, selectedMeta,
    bypassDomains, recents, favorites,
    adblockOn, adblockAvailable,
    togglePower, toggleAdblock,
    selectLocation, toggleFavorite,
    addBypassDomain, removeBypassDomain,
  };
}
