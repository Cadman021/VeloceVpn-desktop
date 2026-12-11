import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App.jsx";
// فونت‌های دیزاین‌سیستم Veloce Carbon — باندل محلی تا CSP (Tauri و
// افزونه) نیازی به دسترسی خارجی نداشته باشد.
import "@fontsource-variable/outfit";
import "@fontsource/geist-sans/400.css";
import "@fontsource/geist-sans/500.css";
import "@fontsource/geist-sans/600.css";
import "@fontsource/geist-sans/700.css";
import "@fontsource/geist-mono/400.css";
import "@fontsource/geist-mono/500.css";
import "@fontsource/geist-mono/600.css";

ReactDOM.createRoot(document.getElementById("root")).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
