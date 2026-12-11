import { useEffect, useRef, useState } from "react";

// پرچم‌ها از flagcdn می‌آیند ولی نباید به آن وابسته باشیم: در ایران
// بدون VPN، flagcdn ممکن است مسدود باشد و درخواست بی‌صدا معلق بماند
// (نه load، نه onError) — نتیجه‌اش یک img خالی است. پس:
//  ۱) کد کشور معتبر (ISO 3166-1 alpha-2) لازم است، وگرنه همان اول
//     fallback می‌شود.
//  ۲) تصویرِ بارگذاری‌شده هرگز با fallback عوض نمی‌شود: هم onLoad ردیابی
//     می‌شود، هم در لحظهٔ تایم‌اوت complete/naturalWidth چک می‌شود (عکس
//     کش‌شده ممکن است قبل از وصل‌شدن onLoad کامل شده باشد).
//  ۳) قبل از تسلیم، یک retry با دور زدن کش داریم — خطای گذرای شبکه یا
//     صفِ پشت درخواست‌های هم‌زمان نباید پرچم سالم را به بج تبدیل کند.
//  ۴) fallback یک بج کد کشور است، نه مستطیل خاکستری بی‌معنا.
const LOAD_TIMEOUT_MS = 6000;
const MAX_ATTEMPTS = 2; // تلاش اول + یک retry
const FLAG_BASE = "https://flagcdn.com/w40";

function isValidCode(code) {
  return typeof code === "string" && /^[a-z]{2}$/.test(code.toLowerCase());
}

export default function Flag({ countryCode, className = "flag-img" }) {
  const code = isValidCode(countryCode) ? countryCode.toLowerCase() : null;
  const [failed, setFailed] = useState(!code);
  const [attempt, setAttempt] = useState(0);
  const loadedRef = useRef(false);
  const imgRef = useRef(null);

  // تغییر کشور در همان تایل (سوییچ تب/لوکیشن) باید وضعیت را ریست کند
  useEffect(() => {
    loadedRef.current = false;
    setFailed(!code);
    setAttempt(0);
  }, [code]);

  // تایم‌اوت هر تلاش: اگر عکس کامل شده (حتی بی‌آنکه onLoad دیده شود)
  // نگهش می‌داریم؛ وگرنه یک retry، و تازه بعد از تلاش آخر fallback.
  useEffect(() => {
    if (!code || failed) return;
    const img = imgRef.current;
    if (img && img.complete && img.naturalWidth > 0) {
      loadedRef.current = true;
      return;
    }
    const t = setTimeout(() => {
      const el = imgRef.current;
      if (el && el.complete && el.naturalWidth > 0) {
        loadedRef.current = true;
        return;
      }
      loadedRef.current = false;
      if (attempt + 1 < MAX_ATTEMPTS) {
        setAttempt(attempt + 1);
      } else {
        setFailed(true);
      }
    }, LOAD_TIMEOUT_MS);
    return () => clearTimeout(t);
  }, [code, failed, attempt]);

  if (failed || !code) {
    return (
      <span className={`${className} flag-fallback`} aria-label={code || "unknown"}>
        {(code || "??").toUpperCase()}
      </span>
    );
  }

  const src = attempt > 0 ? `${FLAG_BASE}/${code}.png?retry=${attempt}` : `${FLAG_BASE}/${code}.png`;

  return (
    <img
      ref={imgRef}
      className={className}
      src={src}
      alt={code}
      onLoad={() => {
        loadedRef.current = true;
      }}
      onError={() => {
        loadedRef.current = false;
        if (attempt + 1 < MAX_ATTEMPTS) {
          setAttempt(attempt + 1);
        } else {
          setFailed(true);
        }
      }}
    />
  );
}
