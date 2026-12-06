import { useEffect, useRef, useState } from "react";

// پرچم‌ها از flagcdn می‌آیند ولی نباید به آن وابسته باشیم: در ایران
// بدون VPN، flagcdn ممکن است مسدود باشد و درخواست بی‌صدا معلق بماند
// (نه load، نه onError) — نتیجه‌اش یک img خالی است. پس:
//  ۱) کد کشور معتبر (ISO 3166-1 alpha-2) لازم است، وگرنه همان اول
//     fallback می‌شود.
//  ۲) اگر تصویر تا مهلت کوتاه *load نشد*، fallback جایگزین می‌شود؛
//     تصویری که با موفقیت load شده هرگز عوض نمی‌شود.
//  ۳) fallback یک بج کد کشور است، نه مستطیل خاکستری بی‌معنا.
const FALLBACK_MS = 4000;
const FLAG_BASE = "https://flagcdn.com/w40";

function isValidCode(code) {
  return typeof code === "string" && /^[a-z]{2}$/.test(code.toLowerCase());
}

export default function Flag({ countryCode, className = "flag-img" }) {
  const code = isValidCode(countryCode) ? countryCode.toLowerCase() : null;
  const [failed, setFailed] = useState(!code);
  const loadedRef = useRef(false);

  // تغییر کشور در همان تایل (سوییچ تب/لوکیشن) باید وضعیت را ریست کند
  useEffect(() => {
    loadedRef.current = false;
    setFailed(!code);
  }, [code]);

  // timeout فقط تا وقتی که تصویر load نشده فعال است؛ به‌محض onLoad
  // تایمر لغو می‌شود تا پرچمِ سالم هرگز به بج تبدیل نشود.
  useEffect(() => {
    if (!code || failed) return;
    const t = setTimeout(() => {
      if (!loadedRef.current) setFailed(true);
    }, FALLBACK_MS);
    return () => clearTimeout(t);
  }, [code, failed]);

  if (failed || !code) {
    return (
      <span className={`${className} flag-fallback`} aria-label={code || "unknown"}>
        {(code || "??").toUpperCase()}
      </span>
    );
  }

  return (
    <img
      className={className}
      src={`${FLAG_BASE}/${code}.png`}
      alt={code}
      loading="lazy"
      onLoad={() => {
        loadedRef.current = true;
      }}
      onError={() => setFailed(true)}
    />
  );
}
