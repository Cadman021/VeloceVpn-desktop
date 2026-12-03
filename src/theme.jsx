import { createContext, useContext, useEffect, useState } from "react";
import { storageGet, storageSet } from "./platform.js";

const ThemeContext = createContext(null);

export function ThemeProvider({ children }) {
  const [theme, setTheme] = useState("dark");

  useEffect(() => {
    (async () => {
      const stored = await storageGet(["theme"]);
      if (stored.theme === "light" || stored.theme === "dark") {
        setTheme(stored.theme);
      }
    })();
  }, []);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
    storageSet({ theme });
  }, [theme]);

  return (
    <ThemeContext.Provider value={{ theme, setTheme }}>
      {children}
    </ThemeContext.Provider>
  );
}

export function useTheme() {
  return useContext(ThemeContext);
}
