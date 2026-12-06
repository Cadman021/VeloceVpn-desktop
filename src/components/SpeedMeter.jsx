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
      // اندازه‌گیری (دانلود ۱MB از داخل تونل) چند ثانیه طول می‌کشد؛
      // پول‌های همپوشان روی هم سوار نمی‌شوند.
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
        // برای عیب‌یابی در devtools؛ متر «—» می‌ماند تا دور بعدی
        console.warn("[speed] measure failed:", err);
      } finally {
        inFlight = false;
      }
    };

    poll();
    const interval = setInterval(poll, 4000);
    return () => {
      cancelled = true;
      clearInterval(interval);
    };
  }, [active]);

  if (!active) return null;

  return (
    <div className="speed-meter">
      <div className="speed-item download">
        <DownloadArrow />
        <span>{t("download")}</span>
        <span className="speed-value">{formatSpeed(down)}</span>
      </div>
      <div className="speed-item upload">
        <UploadArrow />
        <span>{t("upload")}</span>
        <span className="speed-value">{formatSpeed(up)}</span>
      </div>
    </div>
  );
}
