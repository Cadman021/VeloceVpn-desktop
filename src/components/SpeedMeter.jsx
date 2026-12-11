import { useEffect, useState } from "react";
import { api } from "../api.js";
import { DownloadArrow, UploadArrow } from "./icons.jsx";
import { useI18n } from "../i18n.jsx";

function formatSpeed(bytesPerSec) {
  if (bytesPerSec == null) return "—";
  if (bytesPerSec < 1024) return `${bytesPerSec.toFixed(0)} B/s`;
  if (bytesPerSec < 1024 * 1024) return `${(bytesPerSec / 1024).toFixed(1)} KB/s`;
  return `${(bytesPerSec / (1024 * 1024)).toFixed(1)} MB/s`;
}

export default function SpeedMeter({ active }) {
  const { t } = useI18n();
  const [down, setDown] = useState(null);
  const [up, setUp] = useState(null);

  useEffect(() => {
    if (!active) {
      setDown(null);
      setUp(null);
      return;
    }

    let cancelled = false;
    let inFlight = false;
    const poll = async () => {
      // هر پول دو پروب پنجره‌ای (دانلود+آپلود) است و چند ثانیه طول
      // می‌کشد؛ پول‌های همپوشان روی هم سوار نمی‌شوند.
      if (inFlight) return;
      inFlight = true;
      try {
        const data = await api.getSpeed();
        if (!cancelled) {
          // null = اندازه‌گیری در دسترس نیست؛ صادقانه "—" نشان بده،
          // نه 0 B/s گمراه‌کننده
          setDown(data.download_bps ?? null);
          setUp(data.upload_bps ?? null);
        }
      } catch (err) {
        // خطا نباید عدد قدیمی را برای همیشه روی متر قفل کند
        console.warn("[speed] measure failed:", err);
        if (!cancelled) {
          setDown(null);
          setUp(null);
        }
      } finally {
        inFlight = false;
      }
    };

    poll();
    const interval = setInterval(poll, 5000);
    return () => {
      cancelled = true;
      clearInterval(interval);
    };
  }, [active]);

  if (!active) return null;

  return (
    <div className="speed-row">
      <div className="speed-card down">
        <span className="speed-icon">
          <DownloadArrow />
        </span>
        <span>
          <span className="speed-label">{t("download")}</span>
          <span className="speed-value" style={{ display: "block" }}>{formatSpeed(down)}</span>
        </span>
      </div>
      <div className="speed-card up">
        <span className="speed-icon">
          <UploadArrow />
        </span>
        <span>
          <span className="speed-label">{t("upload")}</span>
          <span className="speed-value" style={{ display: "block" }}>{formatSpeed(up)}</span>
        </span>
      </div>
    </div>
  );
}
