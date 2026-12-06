import js from "@eslint/js";
import globals from "globals";
import reactHooks from "eslint-plugin-react-hooks";

export default [
  {
    ignores: [
      "dist/**",
      "dist-extension/**",
      "node_modules/**",
      "src-tauri/**",
      "public/**",
    ],
  },
  js.configs.recommended,
  {
    files: ["src/**/*.{js,jsx}", "scripts/**/*.mjs", "vite.config.*.js", "manifest.config.js"],
    languageOptions: {
      ecmaVersion: 2023,
      sourceType: "module",
      parserOptions: { ecmaFeatures: { jsx: true } },
      globals: {
        ...globals.browser,
        // MV3 service worker / popup context (src/background.js, popup code)
        chrome: "readonly",
        // node scripts (scripts/*.mjs)
        process: "readonly",
        console: "readonly",
        Buffer: "readonly",
      },
    },
    plugins: { "react-hooks": reactHooks },
    rules: {
      ...(reactHooks.configs?.flat?.recommended?.rules ??
        reactHooks.configs?.recommended?.rules ??
        {}),
      // این سه قانون متعلق به linting مبتنی بر react-compiler (v7) هستند و
      // الگوهای موجود اپ را رد می‌کنند. کد تا فاز ۲ (بازنویسی ماشین حالت
      // اتصال) همین شکل را دارد؛ قوانین پایه (rules-of-hooks و
      // exhaustive-deps) فعال می‌مانند.
      "react-hooks/preserve-manual-memoization": "off",
      "react-hooks/set-state-in-effect": "off",
      "react-hooks/immutability": "off",
      "no-unused-vars": ["error", { argsIgnorePattern: "^_", caughtErrors: "none" }],
      "no-console": "off",
    },
  },
];
