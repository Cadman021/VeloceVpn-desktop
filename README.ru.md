# Veloce VPN — десктопное приложение и расширение браузера

<p align="center">
  <img src="app-icon.png" alt="Veloce VPN" width="128" height="128" />
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.fa.md">فارسی</a> · <a href="README.fr.md">Français</a> · <a href="README.zh.md">中文</a> · <b>Русский</b>
</p>

Лёгкий Windows VPN-клиент на **Tauri** и **React**, который управляет [Xray-core](https://github.com/XTLS/Xray-core) напрямую из Rust, — плюс расширение для Chrome/Edge с тем же интерфейсом.

Он скачивает проверенный список серверов с бэкенда Veloce, проверяет каждую конфигурацию Xray по её **подписи Ed25519** перед использованием, подключается через локальный SOCKS-прокси на `127.0.0.1`, а затем маршрутизирует трафик через этот туннель:

| Сборка | Как маршрутизируется трафик |
|---|---|
| **Десктоп (Windows)** | Системно: прокси из настроек Интернета Windows (`HKCU\…\Internet Settings`), поэтому через туннель идёт большинство приложений — не только браузер |
| **Расширение браузера** | Только `chrome.proxy`: через туннель идёт браузер, другие приложения не затрагиваются |

Обе сборки используют один и тот же интерфейс React, одни и те же подписанные статические файлы конфигурации и один формат конфигурации Xray.

> **Статус:** только Windows, v1.1.0. macOS и Linux подготовлены (scaffolded), но прокси-слой ещё не реализован (клиент возвращает там понятную ошибку «не поддерживается»).

---

## Содержание

- [Возможности](#возможности)
- [Скриншоты](#скриншоты)
- [Архитектура](#архитектура)
- [Установка](#установка)
- [Первый запуск](#первый-запуск)
- [Конфиденциальность и безопасность](#конфиденциальность-и-безопасность)
- [Сборка из исходников](#сборка-из-исходников)
- [Поддержка платформ](#поддержка-платформ)
- [Процесс выпуска](#процесс-выпуска)
- [Связанные проекты](#связанные-проекты)
- [Лицензия](#лицензия)

---

## Возможности

- Подключение/отключение в один клик с выбором локации, сгруппированным по странам и городам
- Тест задержки для одного сервера или всего списка плюс ярлык «оптимальный сервер»
- Живые индикаторы пропускной способности и пинга (пропускная способность измеряется через сам туннель)
- Список исключений: домены, которые должны обходить прокси (на десктопе применяется к системному прокси, в расширении — к `chrome.proxy`)
- Вариант конфигурации с блокировкой рекламы (`*.adblock.json` на бэкенде) с автоматическим понижением, если у сервера нет adblock-варианта
- Системный трей с индикатором подключения; закрытие окна скрывает приложение в трей, чтобы случайный клик не разорвал туннель
- Необязательный автозапуск при входе в Windows
- Тёмная/светлая тема и интерфейс на английском, персидском, французском, китайском и русском языках с настоящей RTL-раскладкой для персидского
- **Без Python, без локального HTTP API, без порта 8000**: клиент напрямую получает статические файлы конфигурации и сам запускает Xray
- **Проверка подписи Ed25519**: каждая скачанная конфигурация проверяется по необработанным байтам (sha256 + закреплённый ключ) перед разбором; неподписанные или изменённые конфигурации отклоняются
- Оффлайн-кэш: последний проверенный список серверов загружается и без интернета, с явной пометкой о его устаревании
- Защита от единственного экземпляра и чистое завершение: выход убивает Xray и никогда не оставляет осиротевший прокси или мёртвый порт

---

## Скриншоты

<p align="center">
  <img src="docs/screenshots/home-dark.png" width="240" alt="Главная (тёмная)" />
  <img src="docs/screenshots/settings-dark.png" width="240" alt="Настройки (тёмная)" />
  <img src="docs/screenshots/bypass-dark.png" width="240" alt="Список исключений (тёмная)" />
  <img src="docs/screenshots/home-light.png" width="240" alt="Главная (светлая)" />
  <img src="docs/screenshots/settings-light.png" width="240" alt="Настройки (светлая)" />
</p>

---

## Архитектура

```
┌──────────────────────── Veloce VPN (Tauri shell, Rust) ───────────────────────┐
│  React UI (same code as the extension)                                       │
│      │ invoke()                                                              │
│      ▼                                                                       │
│  Rust commands                                                               │
│  · static fetch (multi-origin, timeouts, byte caps)                          │
│  · Ed25519 signature verify (raw bytes, pinned key)                          │
│  · config hardening (allowlist rebuild, own SOCKS port)                      │
│  · xray lifecycle (spawn, wait, tree-kill, temp cleanup)                     │
│  · system proxy (registry) / tray / autostart / native host registration     │
│      │ spawn                                                                 │
│      ▼                                                                       │
│  xray.exe (bundled resource, SOCKS on the port Rust picked)                  │
└───────────────────────────────────────────────────────────────────────────────┘
```

Расширение выполняет те же задачи через **native messaging host**
(`veloce-native-host.exe`, зарегистрированный как `com.veloce.vpn`) и собирается
из того же ядра Rust. Между частями приложения нет локального HTTP:
десктоп использует команды Tauri, расширение — native messaging.

### Структура репозитория

```
src/                    shared React UI (components, screens, i18n, platform shims)
src/background.js       extension service worker (chrome.proxy + native messaging)
src-tauri/src/lib.rs    shared Rust core: net, signing, xray_config, xray, locations, speed
src-tauri/src/main.rs   desktop app: Tauri commands, registry proxy, tray, autostart
src-tauri/src/bin/veloce-native-host.rs   extension native host (same core)
src-tauri/tauri.conf.json
scripts/                build helpers (extension, frontend, xray runtime, native host)
manifest.config.js      MV3 manifest; the public key is injected at build time
.github/workflows/      CI (build, tests, secret guard) and tagged release pipeline
```

### Где что живёт во время выполнения

| Путь | Назначение |
|---|---|
| `%APPDATA%\com.veloce.vpn\veloce-native-host-manifest.json` | манифест native messaging, записываемый приложением |
| `%APPDATA%\com.veloce.vpn\candidates-cache.json` | последний проверенный список серверов для оффлайн-fallback |
| `%APPDATA%\com.veloce.vpn\xray-current.json` | усиленная конфигурация работающего туннеля; удаляется при остановке |

---

## Установка

1. Откройте страницу [Releases](https://github.com/Cadman021/VeloceVpn-desktop).
2. Скачайте `veloce-vpn_<version>_x64_en-US.msi` (или NSIS-установщик `veloce-vpn_<version>_x64-setup.exe`) для последней версии.
3. Сверьте SHA-256 с `SHA256SUMS.txt` из того же выпуска.
4. Запустите установщик и запустите **Veloce VPN**. У приложения нет сертификата подписи кода, поэтому Windows SmartScreen может предупредить — «Подробнее → Выполнить в любом случае».

**Требования:** Windows 10/11 x64 с WebView2 (предустановлен в текущих сборках). Права администратора не нужны: прокси — это значение реестра для текущего пользователя.

### Расширение браузера

1. Скачайте `veloce-extension.zip` из того же выпуска и распакуйте его.
2. Откройте `chrome://extensions`, включите **Режим разработчика**, выберите **Загрузить распакованное расширение** и укажите распакованную папку.
3. Один раз запустите десктопное приложение: при запуске оно регистрирует native messaging host для ID расширения, скомпилированного в него. Этот ID указан в примечаниях к выпуску и печатается во время сборки.

Расширению нужно установленное десктопное приложение — оно не поставляется со своим рантаймом Xray.

---

## Первый запуск

1. Кнопка питания подключается к последней использовавшейся локации, либо используйте карточку локации / значок молнии, чтобы выбрать и протестировать серверы.
2. Пока идёт подключение, значок трея переключается в состояние «подключено», а окно показывает живую пропускную способность.
3. **Настройки → Язык / Тема** переключает язык интерфейса и палитру.
4. **Список исключений** добавляет домены, которые никогда не должны идти через туннель (например, банковские сайты).
5. Закрытие окна оставляет приложение в трее; **Выход** в меню трея отключается и завершает работу чисто.

---

## Конфиденциальность и безопасность

- Не включены никакие SDK аналитики, рекламы или отчётов о сбоях.
- Клиент получает список серверов и конфигурации Xray с бэкенда Veloce по HTTPS. Этот сервер видит ваш IP-адрес и стандартные метаданные запросов. Источники перечислены в `src-tauri/src/net.rs`.
- **Каждая конфигурация Xray подписана** (Ed25519, отсоединённая `.sig`). Клиент проверяет подпись по точным скачанным байтам перед разбором, выбирает закреплённый публичный ключ по `key_id` и отклоняет любую конфигурацию, не прошедшую проверку, — скомпрометированное зеркало не может подсунуть другую конфигурацию. Как и в Android, в этом выпуске подписаны только файлы конфигураций; подписание манифеста придёт с контрактом v2.
- Скачанные конфигурации рассматриваются как недоверенный ввод: клиент пересобирает конфигурацию по белому списку (только локальный loopback-вход, один outbound прокси известного протокола, проверенные правила блокировки) и никогда не доверяет порту внутри конфигурации.
- Трафик VPN несут сторонние серверы. Veloce не управляет всеми серверами из списка и не может гарантировать политику журналирования оператора.
- Конфигурации серверов содержат учётные данные подключения; они записываются во временный файл в профиле пользователя и удаляются при остановке туннеля.
- Отключение всегда очищает системный прокси. Если приложение аварийно завершилось во время подключения, следующий запуск обнаружит осиротевший прокси, указывающий на мёртвый порт, и очистит его автоматически.
- В окне десктопа принудительно применяется строгий CSP (`csp` в `tauri.conf.json`).
- Никакие ключи подписи или токены не коммитятся в этот репозиторий, а CI падает, если они появятся. См. [SECURITY.md](SECURITY.md).

---

## Сборка из исходников

### Предварительные требования

- Node.js 20+ и npm
- [Rust](https://www.rust-lang.org/tools/install) (stable, MSVC toolchain на Windows)
- Предварительные требования Tauri v1 для Windows (Visual Studio Build Tools с рабочей нагрузкой C++, рантайм WebView2)

### 1. Расширение

```bash
npm install
npm run build:ext          # → dist-extension/
npm run check:extension-id # prints the ID derived from the signing key
```

`build:ext` выводит ID расширения из ключа подписи, закрепляет его в
`dist-extension/manifest.json` (`key`) и записывает в
`dist-extension/.extension-id`. При первом запуске генерируется свежий ключ, и он
игнорируется git. Чтобы переиспользовать конкретный ключ (например, уже
установленный вашими пользователями), положите его в `veloce-extension-key.pem` в корне
репозитория.

### 2. Рантайм Xray

Десктопное приложение и native host запускают `xray.exe` как встроенный ресурс. Он
не коммитится; поместите его в `src-tauri/binaries/` самостоятельно (скачайте из
[релизов Xray-core](https://github.com/XTLS/Xray-core/releases)):

```bash
cp xray.exe <repo>/src-tauri/binaries/
# geoip.dat and geosite.dat are committed; replace them if you want newer maps
```

Native messaging host собирается из исходников этого репозитория:

```bash
npm run native-host        # → src-tauri/binaries/veloce-native-host.exe
```

### 3. Запуск в разработке

```bash
npm run dev:desktop     # Tauri window with hot reload (Vite on 127.0.0.1:1420)
npm run dev:ext         # extension dev server (Vite on 127.0.0.1:5173)
```

### 4. Сборка установщиков

```bash
npm run build:desktop   # build:ext → frontend → native host → `tauri build`
                        # → MSI and NSIS in src-tauri/target/release/bundle/
```

`npm run build:desktop` читает `dist-extension/.extension-id` и передаёт его в
сборку фронтенда через `VITE_EXTENSION_ID`, чтобы регистрация native messaging
всегда соответствовала отправленному вами расширению. Если `build:ext` не запускался,
приложение всё равно соберётся, но регистрация native messaging будет пропущена с предупреждением.

В `src-tauri/binaries/` ничего не коммитится, кроме файлов геоданных Xray:
сам Xray поставляется шагом выше, а native host собирается из исходников
этого репозитория.

---

## Поддержка платформ

| | Windows | macOS | Linux |
|---|---|---|---|
| Десктопное приложение | ✅ системный прокси через реестр | 🚧 нужен `networksetup` | 🚧 нужен `gsettings`/`nmcli` |
| Расширение | ✅ Chrome / Edge | ✅ Chrome / Edge | ✅ Chrome / Edge |

Прокси-слой живёт в модуле `win_proxy` в `src-tauri/src/main.rs`; добавление платформы означает
реализовать для неё `enable`/`disable`/`is_active` и убрать
заглушки `not(target_os = "windows")`.

---

## Процесс выпуска

1. Обновите `version` в `package.json`, `src-tauri/tauri.conf.json` и `src-tauri/Cargo.toml`, затем обновите [CHANGELOG.md](CHANGELOG.md).
2. Закоммитьте, затем поставьте тег: `git tag -a v1.0.0 -m "v1.0.0"`.
3. Отправьте тег: `git push origin v1.0.0`.

[`.github/workflows/release.yml`](.github/workflows/release.yml) затем собирает и
прикладывает к GitHub-релизу:

| Ассет | Содержимое |
|---|---|
| `veloce-vpn_<version>_x64_en-US.msi` | Windows MSI-установщик (WiX) |
| `veloce-vpn_<version>_x64-setup.exe` | Windows NSIS-установщик |
| `veloce-extension.zip` | Распакованное MV3-расширение |
| `SHA256SUMS.txt` | Хеши всех перечисленных ассетов |

Linux-задача по-прежнему собирает артефакты `.deb` и AppImage, но они
**не** прикладываются к релизу: прокси-слой существует только для Windows, поэтому такие
пакеты устанавливались бы и запускались, но никогда не создавали бы туннель. Задача работает в
режиме `continue-on-error` и не блокирует релиз.

Windows-задаче нужен рантайм Xray (см.
[Сборка из исходников](#сборка-из-исходников)). Она получает его в шаге `prepare`
(`scripts/prepare-sidecar.mjs`) из zip-архива:

1. Запакуйте **`xray.exe`** (при желании со свежими `geoip.dat`/`geosite.dat`) и
   загрузите как ассет релиза под тегом `xray-v<version>`. Это сохраняет стабильный
   публичный HTTPS URL и не требует дополнительных секретов:

   ```powershell
   Compress-Archive -Path xray.exe -DestinationPath veloce-xray-1.1.0.zip -Force
   gh release create xray-v1.1.0 veloce-xray-1.1.0.zip \
     --title "Xray runtime v1.1.0" --notes "Xray binary for the desktop installer."
   ```

2. Добавьте репозиторную **переменную** `VELOCE_XRAY_ARTIFACT` с этим URL:

   ```bash
   gh variable set VELOCE_XRAY_ARTIFACT -R Cadman021/VeloceVpn-desktop \
     -b https://github.com/Cadman021/VeloceVpn-desktop/releases/download/xray-v1.1.0/veloce-xray-1.1.0.zip
   ```

Обычный бакет или статический хостинг работает так же хорошо — всё, что отдаёт zip
по HTTPS. Для *приватного* ассета положите токен в `VELOCE_SIDECAR_TOKEN`
(`GITHUB_TOKEN` — запасной вариант). Старое имя переменной `VELOCE_SIDECAR_ARTIFACT`
по-прежнему поддерживается. Если `VELOCE_XRAY_ARTIFACT` не задан, задача пишет
предупреждение и публикует только shell-установщик, поэтому отсутствующий артефакт никогда не
будет молчаливым.

Локально тот же скрипт работает против папки:

```powershell
$env:VELOCE_XRAY_DIR="C:\path\to\binaries"
node scripts/prepare-sidecar.mjs
```

### ID расширения между релизами

`VELOCE_EXTENSION_KEY` (репозиторный **секрет**) хранит приватный PEM-ключ, который
фиксирует ID расширения. Если он задан, каждый релиз поставляет один и тот же ID, и пользователи
сохраняют установленное расширение. Без него каждый запуск генерирует одноразовый ключ,
ID меняется, а сводка печатает предупреждение.

Как сгенерировать и установить свежий ключ:

```bash
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out veloce-extension-key.pem
npm run check:extension-id                          # e.g. ebgi…pnb
gh secret set VELOCE_EXTENSION_KEY -R Cadman021/VeloceVpn-desktop < veloce-extension-key.pem
```

ID, который печатает эта команда, и следует публиковать в примечаниях к выпуску.

---

## Связанные проекты

- [Veloce VPN для Android](https://github.com/Cadman021/VeloceVpn-android) — Flutter-клиент с TUN-режимом и разделённым туннелированием
- Бэкенд Veloce — запланированный конвейер, который собирает, проверяет здоровье и публикует подписанные конфигурации Xray как статические файлы на GitHub Pages / Cloudflare Pages

---

## Лицензия

Распространяется по **GNU Affero General Public License v3.0**
([LICENSE](LICENSE)) — та же лицензия, что и у Android-клиента.

Veloce включает или запускает следующие сторонние компоненты:

| Компонент | Лицензия |
|---|---|
| [Xray-core](https://github.com/XTLS/Xray-core) | MPL-2.0 |
| [Tauri](https://github.com/tauri-apps/tauri) | Apache-2.0 / MIT |
| [React](https://github.com/facebook/react) | MIT |

Бинарники Xray **не** распространяются в этом репозитории; поставьте их
самостоятельно по шагам выше.

---

<p align="center">
  Собрано <a href="https://github.com/Cadman021">Cadman</a>
</p>
