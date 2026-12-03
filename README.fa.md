<div dir="rtl">

# Veloce VPN — نسخه دسکتاپ و افزونه مرورگر

<p align="center">
  <img src="app-icon.png" alt="Veloce VPN" width="128" height="128" />
</p>

<p align="center">
  <a href="README.md">English</a> · <b>فارسی</b>
</p>

یک کلاینت سبک VPN برای ویندوز که با **Tauri**، **React** و یک sidecar پایتونی نوشته شده و موتور آن [Xray-core](https://github.com/XTLS/Xray-core) است — به‌همراه یک افزونه‌ی کروم/اج که دقیقاً از همان رابط کاربری استفاده می‌کند.

برنامه لیست سرورهای تست‌شده را از بک‌اند Veloce می‌گیرد، از طریق پروکسی SOCKS محلی روی `127.0.0.1:27080` وصل می‌شود و ترافیک را از آن مسیر عبور می‌دهد:

| نسخه | نحوه‌ی عبور ترافیک |
|---|---|
| **دسکتاپ (ویندوز)** | سراسری: پروکسی سیستمی ویندوز (`HKCU\…\Internet Settings`) — یعنی بیشتر برنامه‌ها، نه فقط مرورگر |
| **افزونه مرورگر** | فقط `chrome.proxy`: مرورگر از تونل رد می‌شود، بقیه برنامه‌ها دست‌نخورده |

هر دو از یک رابط کاربری React، یک API بک‌اند و یک فرمت کانفیگ Xray استفاده می‌کنند.

> **وضعیت:** فعلاً فقط ویندوز، نسخه ۱.۰.۰. مک و لینوکس اسکلت دارند ولی لایه‌ی پروکسی پیاده‌سازی نشده (کلاینت در آن پلتفرم‌ها خطای واضح «پشتیبانی نمی‌شود» برمی‌گرداند).

---

## فهرست

- [امکانات](#امکانات)
- [اسکرین‌شات‌ها](#اسکرینشاتها)
- [معماری](#معماری)
- [نصب](#نصب)
- [اولین اجرا](#اولین-اجرا)
- [حریم خصوصی و امنیت](#حریم-خصوصی-و-امنیت)
- [بیلد از سورس](#بیلد-از-سورس)
- [پشتیبانی از پلتفرم‌ها](#پشتیبانی-از-پلتفرمها)
- [فرآیند انتشار](#فرآیند-انتشار)
- [پروژه‌های مرتبط](#پروژههای-مرتبط)
- [لایسنس](#لایسنس)

---

## امکانات

- اتصال و قطع با یک کلیک، همراه با انتخاب لوکیشن گروه‌بندی‌شده بر اساس کشور و شهر
- تست پینگ برای یک سرور یا همه‌ی سرورها، به‌علاوه‌ی میان‌بر «بهترین سرور»
- نمایش زنده‌ی سرعت و پینگ
- لیست استثنا (Bypass): دامنه‌هایی که نباید از پروکسی رد شوند — دسکتاپ روی پروکسی سیستمی اعمال می‌کند و افزونه روی `chrome.proxy`
- کانفیگ جداگانه برای حذف تبلیغات (`*.adblock.json` روی بک‌اند)
- آیکون system tray با نشانگر وضعیت اتصال؛ بستن پنجره فقط آن را مخفی می‌کند تا یک کلیک اشتباه تونل را قطع نکند
- اجرای خودکار در هنگام روشن شدن ویندوز (اختیاری)
- تم تاریک/روشن و رابط کاربری به انگلیسی، فارسی، فرانسوی، چینی و روسی، با چیدمان واقعی راست‌به‌چپ برای فارسی
- محافظ تک‌نمونه‌ای و پاک‌سازی sidecar: با خروج، درخت پردازه‌ی بک‌اند (هم worker یویکورن و هم Xray) کشته می‌شود و پورت ۸۰۰۰ یتیم نمی‌ماند
- بک‌اند فقط روی loopback گوش می‌دهد و هر فراخوانی API یک توکن اختصاصی هر نصب همراه دارد که در زمان استارت ساخته می‌شود

---

## اسکرین‌شات‌ها

<!-- تصاویر را در docs/screenshots/ بگذار و اینجا ارجاع بده، مثلاً:
<p align="center">
  <img src="docs/screenshots/connected-dark.png" width="260" alt="متصل" />
  <img src="docs/screenshots/locations.png" width="260" alt="لوکیشن‌ها" />
  <img src="docs/screenshots/settings-light.png" width="260" alt="تنظیمات" />
</p>
-->

_هنوز اسکرین‌شاتی افزوده نشده است._

---

## معماری

```
┌──────────────────────── Veloce VPN (پوسته Tauri، Rust) ───────────────────────┐
│  رابط کاربری React (همان کدِ افزونه)                                          │
│      │ invoke()                    │ fetch + توکن Bearer                      │
│      ▼                             ▼                                          │
│  دستورهای Rust                http://127.0.0.1:8000/api/v1  ─┐                │
│  · پروکسی سیستمی (رجیستری)                                    │                │
│  · tray / اجرای خودکار / ثبت نیتیو-هاست                       │                │
│  · خواندن فایل توکن                                           │                │
│      │ spawn (sidecar)                                        │                │
│      ▼                                                        ▼                │
│  backend.exe (بسته PyInstaller)  ──اجرا──▶  xray.exe (SOCKS ۲۷۰۸۰)            │
└───────────────────────────────────────────────────────────────────────────────┘
```

افزونه از طریق یک **native messaging host** (`veloce-native-host.exe` که با نام
`com.veloce.vpn` ثبت می‌شود) به همان بک‌اند وصل می‌شود؛ این تنها راه مجازِ گفت‌وگوی
افزونه‌ی مرورگر با یک پردازه‌ی محلی است.

### ساختار ریپو

```
src/                    رابط کاربری مشترک React (کامپوننت‌ها، صفحات، i18n، لایه‌ی پلتفرم)
src/background.js       service worker افزونه (chrome.proxy + native messaging)
src-tauri/src/main.rs   Rust: پروکسی رجیستری، tray، اجرای خودکار، sidecar، نیتیو-هاست
src-tauri/tauri.conf.json
scripts/                اسکریپت‌های بیلد (افزونه، فرانت، sidecar بک‌اند، نیتیو-هاست)
manifest.config.js      مانیفست MV3؛ کلید عمومی در زمان بیلد تزریق می‌شود
.github/workflows/      CI (بیلد + گاردِ سکرت) و خط انتشار تگ
```

### مسیر فایل‌ها در زمان اجرا

| مسیر | کاربرد |
|---|---|
| `%APPDATA%\Veloce VPN\api_token` | توکن Bearer که بک‌اند در اولین استارت می‌سازد |
| `%APPDATA%\com.veloce.vpn\veloce-native-host-manifest.json` | مانیفست نیتیو-مسجینگ که برنامه می‌نویسد |
| `%APPDATA%\com.veloce.vpn\backend.log` | خروجی stdout/stderr بک‌اند، با چرخش در ۵ مگابایت |

---

## نصب

۱. صفحه‌ی [Releases](https://github.com/Cadman021/VeloceVpn-desktop/releases) را باز کن.
۲. فایل `veloce-vpn_1.0.0_x64_en-US.msi` (یا نصب‌کننده‌ی NSIS با نام `veloce-vpn_1.0.0_x64-setup.exe`) را دانلود کن.
۳. هش SHA-256 را با `SHA256SUMS.txt` همان نسخه مقایسه کن.
۴. نصب‌کننده را اجرا کن و **Veloce VPN** را باز کن. برنامه گواهی امضای کد ندارد، پس ممکن است ویندوز SmartScreen هشدار بدهد — «More info» و بعد «Run anyway».

**پیش‌نیازها:** ویندوز ۱۰/۱۱ نسخه ۶۴ بیتی با WebView2 (روی نسخه‌های فعلی از قبل نصب است). به دسترسی ادمین نیازی نیست: پروکسی یک مقدار رجیستری per-user است.

### افزونه‌ی مرورگر

۱. فایل `veloce-extension.zip` را از همان نسخه دانلود و از حالت فشرده خارج کن.
۲. `chrome://extensions` را باز کن، **Developer mode** را فعال کن، **Load unpacked** را بزن و پوشه را انتخاب کن.
۳. یک بار برنامه‌ی دسکتاپ را اجرا کن: در استارتاپ، نیتیو-هاست را برای همان ID افزونه‌ای که در بیلد داخل برنامه آمده ثبت می‌کند. این ID در یادداشت‌های نسخه و در خروجی بیلد چاپ می‌شود.

افزونه به نصب بودن نسخه‌ی دسکتاپ نیاز دارد — موتور Xray جداگانه‌ای همراه خود ندارد.

---

## اولین اجرا

۱. دکمه‌ی پاور به آخرین لوکیشن متصل می‌شود؛ برای انتخاب و تست سرور از کارت لوکیشن یا آیکون صاعقه استفاده کن.
۲. در حالت اتصال، آیکون tray به وضعیت «متصل» تغییر می‌کند و پنجره سرعت زنده را نشان می‌دهد.
۳. **تنظیمات → زبان / تم** برای تغییر زبان و پالت رنگ.
۴. **لیست استثنا** دامنه‌هایی را اضافه می‌کند که هرگز نباید از تونل رد شوند (مثلاً سایت بانک).
۵. بستن پنجره برنامه را در tray نگه می‌دارد؛ گزینه‌ی **Quit** در منوی tray اتصال را قطع و برنامه را تمیز می‌بندد.

---

## حریم خصوصی و امنیت

- هیچ SDK آنالیتیکس، تبلیغات یا گزارش کرش در برنامه نیست.
- کلاینت لیست سرورها و کانفیگ Xray را از بک‌اند Veloce می‌گیرد. مثل هر درخواست HTTPS دیگری، آن سرور آدرس IP و متادیتای استاندارد درخواست را می‌بیند. آدرس بک‌اند در `src/api.js` قابل تغییر است.
- بک‌اند محلی فقط روی loopback گوش می‌دهد و یک توکن Bearer لازم دارد که در `%APPDATA%\Veloce VPN\api_token` نگه‌داری می‌شود. توکن برای هر نصب یکتا ساخته می‌شود و از دستگاه خارج نمی‌شود.
- ترافیک VPN از سرورهای شخص ثالث عبور می‌کند. Veloce همه‌ی سرورهای لیست را اداره نمی‌کند و نمی‌تواند سیاست لاگ‌گیری اپراتورها را تضمین کند.
- کانفیگ سرورها شامل اعتبارنامه‌ی اتصال است؛ در یک فایل موقت کنار sidecar نوشته می‌شود و با توقف تونل حذف می‌گردد.
- قطع اتصال همیشه پروکسی سیستمی را پاک می‌کند. اگر برنامه در حالت اتصال کرش کند، دوباره بازش کن و قطع کن، یا پروکسی را دستی پاک کن.
- هیچ کلید امضا یا توکنی در این ریپو commit نمی‌شود و CI در صورت وجود، fail می‌کند. [SECURITY.md](SECURITY.md) را ببین.

---

## بیلد از سورس

### پیش‌نیازها

- Node.js نسخه ۲۰ یا بالاتر و npm
- [Rust](https://www.rust-lang.org/tools/install) (نسخه stable، تولچین MSVC روی ویندوز)
- پیش‌نیازهای Tauri v1 برای ویندوز (Visual Studio Build Tools با workload ++C و رانتایم WebView2)
- اختیاری، برای sidecar بک‌اند: پایتون ۳.۱۱+، PyInstaller و سورس بک‌اند (`main.py`، `config.py` و …). **آن سورس‌ها جزو این ریپو نیستند.**

### ۱. افزونه

```bash
npm install
npm run build:ext          # → dist-extension/
npm run check:extension-id # ID مشتق‌شده از کلید امضا را چاپ می‌کند
```

`build:ext` شناسه‌ی افزونه را از کلید امضا مشتق می‌کند، در
`dist-extension/manifest.json` (فیلد `key`) pin می‌کند و در
`dist-extension/.extension-id` ذخیره می‌کند. در اولین اجرا یک کلید تازه ساخته
می‌شود که در gitignore است. برای استفاده از کلید مشخص (مثلاً همان کلیدی که
کاربرانت از قبل نصب کرده‌اند)، فایل را با نام `veloce-extension-key.pem` در ریشه‌ی
ریپو بگذار.

### ۲. sidecar بک‌اند و Xray

برنامه‌ی دسکتاپ یک sidecar با نام `backend-<target-triple>.exe` اجرا می‌کند. یا:

```powershell
$env:VELOCE_BACKEND_SRC="C:\path\to\Veloce-Githab"
npm run backend
```

یا دستی:

```bash
cd /path/to/Veloce-Githab
pip install -r requirements.txt pyinstaller
pyinstaller --onefile --name backend main.py
cp dist/backend.exe <repo>/src-tauri/binaries/backend-x86_64-pc-windows-msvc.exe
cp xray.exe geoip.dat geosite.dat <repo>/src-tauri/binaries/
```

دستور `rustc -vV` مقدار دقیق target triple را نشان می‌دهد (خط `host:`).

نیتیو-هاست هم به همین شکل ساخته می‌شود:

```powershell
$env:VELOCE_NATIVE_HOST_SRC="C:\path\to\native-host"
npm run native-host        # → src-tauri/binaries/veloce-native-host.exe
```

### ۳. اجرا در حالت توسعه

```bash
npm run dev:desktop     # پنجره Tauri با hot reload (Vite روی 127.0.0.1:1420)
npm run dev:ext         # سرور توسعه افزونه (Vite روی 127.0.0.1:5173)
```

### ۴. ساخت نصب‌کننده

```bash
npm run build:desktop   # build:ext → فرانت → `tauri build`
                        # → MSI و NSIS در src-tauri/target/release/bundle/
```

`npm run build:desktop` فایل `dist-extension/.extension-id` را می‌خواند و از طریق
`VITE_EXTENSION_ID` به بیلد فرانت می‌دهد، تا ثبت نیتیو-هاست همیشه با همان
افزونه‌ای که منتشر می‌کنی هم‌خوان باشد. اگر `build:ext` اجرا نشده باشد، برنامه
باز هم بیلد می‌شود ولی ثبت نیتیو-هاست با یک هشدار رد می‌شود.

از زیر `src-tauri/binaries/` چیزی commit نمی‌شود به‌جز فایل‌های geodata شیء Xray:
sidecar، خود Xray و نیتیو-هاست را با مراحل بالا تهیه می‌کنی.

---

## پشتیبانی از پلتفرم‌ها

| | ویندوز | مک | لینوکس |
|---|---|---|---|
| اپ دسکتاپ | ✅ پروکسی سیستمی با رجیستری | 🚧 نیاز به `networksetup` | 🚧 نیاز به `gsettings`/`nmcli` |
| افزونه | ✅ کروم / اج | ✅ کروم / اج | ✅ کروم / اج |

لایه‌ی پروکسی در ماژول `win_proxy` داخل `src-tauri/src/main.rs` است؛ افزودن یک
پلتفرم یعنی پیاده‌سازی `enable`/`disable`/`is_active` برای آن و حذف stubهای
`not(target_os = "windows")`.

---

## فرآیند انتشار

۱. مقدار `version` را در `package.json`، `src-tauri/tauri.conf.json` و `src-tauri/Cargo.toml` بالا ببر و [CHANGELOG.md](CHANGELOG.md) را به‌روز کن.
۲. کامیت کن، بعد تگ بزن: `git tag -a v1.0.0 -m "v1.0.0"`.
۳. تگ را push کن: `git push origin v1.0.0`.

فایل [`.github/workflows/release.yml`](.github/workflows/release.yml) بعد از آن بیلد
می‌کند و این‌ها را به GitHub Release پیوست می‌کند:

| فایل | محتوا |
|---|---|
| `veloce-vpn_<version>_x64_en-US.msi` | نصب‌کننده MSI ویندوز (WiX) |
| `veloce-vpn_<version>_x64-setup.exe` | نصب‌کننده NSIS ویندوز |
| `veloce-extension.zip` | افزونه‌ی MV3 آماده‌ی نصب |
| `SHA256SUMS.txt` | هش همه‌ی فایل‌های بالا |

job لینوکس هنوز `.deb` و AppImage می‌سازد، ولی آن‌ها به ریلیز **پیوست
نمی‌شوند**: لایه‌ی پروکسی فقط ویندوز است، پس این بسته‌ها نصب و اجرا می‌شوند
ولی هرگز تونل نمی‌سازند. آن job با `continue-on-error` اجرا می‌شود و مانع
انتشار نسخه نمی‌شود.

job ویندوز برای ساخت نصب‌کننده‌ی *کارکردی* به sidecar بک‌اند نیاز
دارد (بخش [بیلد از سورس](#بیلد-از-سورس)). این مرحله با یک قدمِ `prepare`
(`scripts/prepare-sidecar.mjs`) از یک آرشیو zip گرفته می‌شود:

۱. sidecar را روی یک ماشین ویندوز بساز:

   ```powershell
   node scripts/build-backend.mjs      # → backend-<triple>.exe + xray.exe
   node scripts/build-native-host.mjs  # → veloce-native-host.exe
   ```

۲. سه فایل **`backend-*.exe`، `xray.exe` و `veloce-native-host.exe`** را با هم zip
   کن و به‌عنوان asset یک ریلیز با تگ `sidecar-v<version>` آپلود کن. این‌طور یک
   آدرس HTTPS پایدار داری و به سکرت اضافه‌ای هم نیاز نیست:

   ```powershell
   Compress-Archive -Path backend-x86_64-pc-windows-msvc.exe,xray.exe,veloce-native-host.exe `
                    -DestinationPath veloce-sidecar-1.0.0.zip -Force
   gh release create sidecar-v1.0.0 veloce-sidecar-1.0.0.zip `
     --title "Sidecar v1.0.0" --notes "باینری‌های بک‌اند و Xray برای نصب‌کننده دسکتاپ."
   ```

۳. متغیر ریپو `VELOCE_SIDECAR_ARTIFACT` را با آن آدرس ست کن:

   ```bash
   gh variable set VELOCE_SIDECAR_ARTIFACT -R Cadman021/VeloceVpn-desktop      -b https://github.com/Cadman021/VeloceVpn-desktop/releases/download/sidecar-v1.0.0/veloce-sidecar-1.0.0.zip
   ```

یک باکت ساده یا هر هاست استاتیکی که zip را روی HTTPS سرو کند هم کافی است. اگر
asset خصوصی است، توکن را در `VELOCE_SIDECAR_TOKEN` بگذار (`GITHUB_TOKEN` هم
به‌عنوان fallback استفاده می‌شود). اگر `VELOCE_SIDECAR_ARTIFACT` ست نشده باشد،
job هشدار می‌دهد و نصب‌کننده‌ی بدون تونل منتشر می‌کند — هیچ‌وقت بی‌صدا رد نمی‌شود.

با هر بالا بردن نسخه‌ی کلاینت، یک ریلیز `sidecar-v<version>` متناظر بساز و متغیر
را به‌روز کن؛ لازم نیست دو نسخه یکی باشند، ولی هم‌تراز نگه‌داشتنشان پشتیبانی را
ساده‌تر می‌کند.

لوکال هم با همان اسکریپت روی یک پوشه کار می‌کند:

```powershell
$env:VELOCE_SIDECAR_DIR="C:\path	oinaries"
node scripts/prepare-sidecar.mjs
```

### شناسه‌ی افزونه بین نسخه‌ها

سکرت `VELOCE_EXTENSION_KEY` کلید خصوصی PEM را نگه می‌دارد که ID افزونه را ثابت
می‌کند. با ست بودن آن، همه‌ی نسخه‌ها یک ID دارند و کاربران افزونه‌ی نصب‌شده را
نگه می‌دارند. بدون آن، هر اجرا یک کلید موقت می‌سازد، ID عوض می‌شود و در خلاصه‌ی
اجرا هشدار چاپ می‌شود.

برای ساخت و نصب کلید تازه:

```bash
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out veloce-extension-key.pem
npm run check:extension-id
gh secret set VELOCE_EXTENSION_KEY -R Cadman021/VeloceVpn-desktop < veloce-extension-key.pem
```

همان ID که دستور بالا چاپ می‌کند را در یادداشت‌های نسخه منتشر کن.

---

## پروژه‌های مرتبط

- [Veloce VPN برای اندروید](https://github.com/Cadman021/VeloceVpn-android) — کلاینت Flutter با TUN mode و split tunneling
- بک‌اند Veloce — یک پایپ‌لاین زمان‌بندی‌شده که کانفیگ‌های Xray را جمع‌آوری، تست و امضا می‌کند و به‌صورت فایل استاتیک روی GitHub Pages / Cloudflare Pages منتشر می‌کند

---

## لایسنس

تحت **GNU Affero General Public License v3.0** منتشر شده است
([LICENSE](LICENSE)) — همان لایسنس نسخه‌ی اندروید.

Veloce این اجزای شخص ثالث را همراه دارد یا اجرا می‌کند:

| جزء | لایسنس |
|---|---|
| [Xray-core](https://github.com/XTLS/Xray-core) | MPL-2.0 |
| [Tauri](https://github.com/tauri-apps/tauri) | Apache-2.0 / MIT |
| [React](https://github.com/facebook/react) | MIT |

باینری‌های Xray و بک‌اند پایتونی در این ریپو توزیع **نمی‌شوند**؛ خودت با مراحل
بالا بسازشان.

---

<p align="center">
  ساخته‌شده توسط <a href="https://github.com/Cadman021">Cadman</a>
</p>

</div>
