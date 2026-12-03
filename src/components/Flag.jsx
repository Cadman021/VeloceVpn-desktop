const FLAG_FALLBACK =
  "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='28' height='20'><rect width='28' height='20' fill='%232a2d37' rx='3'/></svg>";

export default function Flag({ countryCode, className = "flag-img" }) {
  const src = countryCode
    ? `https://flagcdn.com/w40/${countryCode.toLowerCase()}.png`
    : FLAG_FALLBACK;

  return (
    <img
      className={className}
      src={src}
      alt={countryCode || "flag"}
      onError={(e) => {
        e.currentTarget.onerror = null;
        e.currentTarget.src = FLAG_FALLBACK;
      }}
    />
  );
}
