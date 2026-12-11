# Veloce VPN — 桌面应用与浏览器扩展

<p align="center">
  <img src="app-icon.png" alt="Veloce VPN" width="128" height="128" />
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.fa.md">فارسی</a> · <a href="README.fr.md">Français</a> · <b>中文</b> · <a href="README.ru.md">Русский</a>
</p>

一个轻量级 Windows VPN 客户端，使用 **Tauri** 和 **React** 构建，直接通过 Rust 驱动 [Xray-core](https://github.com/XTLS/Xray-core)——还有一个复用同一界面的 Chrome/Edge 扩展。

它从 Veloce 后端下载经过健康检查的服务器列表，在使用前用 **Ed25519 签名**验证每一个 Xray 配置，通过 `127.0.0.1` 上的本地 SOCKS 代理连接，然后将流量路由到该隧道：

| 版本 | 流量路由方式 |
|---|---|
| **桌面版（Windows）** | 全系统：Windows Internet 设置代理（`HKCU\…\Internet Settings`），因此不仅仅是浏览器，大多数应用都会经过隧道 |
| **浏览器扩展** | 仅 `chrome.proxy`：只有浏览器经过隧道，其他应用不受影响 |

两者共享相同的 React 界面、相同的签名静态配置文件和相同的 Xray 配置格式。

> **状态：** 仅 Windows，v1.1.0。macOS 和 Linux 已有脚手架，但代理层尚未实现（客户端在这些平台上会返回明确的“不支持”错误）。

---

## 目录

- [功能特性](#功能特性)
- [截图](#截图)
- [架构](#架构)
- [安装](#安装)
- [首次运行](#首次运行)
- [隐私与安全](#隐私与安全)
- [从源码构建](#从源码构建)
- [平台支持](#平台支持)
- [发布流程](#发布流程)
- [相关项目](#相关项目)
- [许可证](#许可证)

---

## 功能特性

- 一键连接/断开，带按国家和城市分组的位置选择器
- 单个服务器或整个列表的延迟测试，以及“最佳服务器”快捷方式
- 实时吞吐量和延迟指示器（吞吐量通过隧道本身测量）
- 绕过列表：应跳过代理的域名（桌面版应用于系统代理，扩展应用到 `chrome.proxy`）
- 广告拦截配置变体（后端上的 `*.adblock.json`），当服务器没有广告拦截变体时自动降级
- 带连接状态指示器的系统托盘；关闭窗口会隐藏到托盘，避免误点断开隧道
- 可选的 Windows 登录自启动
- 深色/浅色主题，界面支持英语、波斯语、法语、中文和俄语，波斯语具有真实的 RTL 布局
- **没有 Python、没有本地 HTTP API、没有 8000 端口**：客户端直接获取静态配置文件并自己运行 Xray
- **Ed25519 签名验证**：每个下载的配置在解析前都会对原始字节进行验证（sha256 + 固定密钥）；无签名或被篡改的配置会被拒绝
- 离线缓存：没有网络时仍能加载最后验证过的服务器列表，并明确标记为过期
- 单实例保护和干净退出：退出会杀死 Xray，绝不会留下孤儿代理或死端口

---

## 截图

<p align="center">
  <img src="docs/screenshots/home-dark.png" width="240" alt="主页（深色）" />
  <img src="docs/screenshots/settings-dark.png" width="240" alt="设置（深色）" />
  <img src="docs/screenshots/bypass-dark.png" width="240" alt="绕过列表（深色）" />
  <img src="docs/screenshots/home-light.png" width="240" alt="主页（浅色）" />
  <img src="docs/screenshots/settings-light.png" width="240" alt="设置（浅色）" />
</p>

---

## 架构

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

扩展通过 **原生消息宿主**
（`veloce-native-host.exe`，注册为 `com.veloce.vpn`）执行相同的工作，由
同一个 Rust 核心构建。应用各部分之间没有本地回环 HTTP：桌面版使用
Tauri 命令，扩展使用原生消息。

### 仓库结构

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

### 运行时文件位置

| 路径 | 用途 |
|---|---|
| `%APPDATA%\com.veloce.vpn\veloce-native-host-manifest.json` | 应用写入的原生消息清单 |
| `%APPDATA%\com.veloce.vpn\candidates-cache.json` | 最后验证过的服务器列表，用于离线回退 |
| `%APPDATA%\com.veloce.vpn\xray-current.json` | 运行中隧道的加固配置；停止时删除 |

---

## 安装

1. 打开 [Releases](https://github.com/Cadman021/VeloceVpn-desktop) 页面。
2. 下载最新版本的 `veloce-vpn_<version>_x64_en-US.msi`（或 NSIS 安装程序 `veloce-vpn_<version>_x64-setup.exe`）。
3. 将 SHA-256 与同一发布中的 `SHA256SUMS.txt` 进行对比。
4. 运行安装程序并启动 **Veloce VPN**。应用没有代码签名证书，Windows SmartScreen 可能会警告——点击“更多信息 → 仍然运行”。

**要求：** Windows 10/11 x64，带 WebView2（当前版本已预装）。不需要管理员权限：代理是按用户的注册表值。

### 浏览器扩展

1. 从同一发布中下载 `veloce-extension.zip` 并解压。
2. 打开 `chrome://extensions`，启用**开发者模式**，选择**加载已解压的扩展程序**，然后选择解压后的文件夹。
3. 启动一次桌面应用：启动时它会为编译时嵌入的扩展 ID 注册原生消息宿主。该 ID 列在发布说明中，并在构建时打印。

扩展需要安装桌面应用——它不附带自己的 Xray 运行时。

---

## 首次运行

1. 电源按钮会连接到最后使用的位置，或使用位置卡片/闪电图标选择和测试服务器。
2. 连接期间，托盘图标切换到“已连接”状态，窗口显示实时吞吐量。
3. **设置 → 语言 / 主题**可切换界面语言和配色。
4. **绕过列表**添加绝不应经过隧道的域名（例如银行网站）。
5. 关闭窗口会使应用保留在托盘中；从托盘菜单**退出**会断开连接并干净退出。

---

## 隐私与安全

- 未包含任何分析、广告或崩溃报告 SDK。
- 客户端通过 HTTPS 从 Veloce 后端获取服务器列表和 Xray 配置。该服务器能看到你的 IP 地址和标准请求元数据。源站列表在 `src-tauri/src/net.rs` 中。
- **每个 Xray 配置都是签名的**（Ed25519，分离式 `.sig`）。客户端在解析前对下载的精确字节验证签名，按 `key_id` 选择固定公钥，并拒绝任何验证失败的配置——被攻破的镜像无法塞给你不同的配置。与 Android 一样，此版本仅签名配置文件；清单签名将在合约 v2 中到来。
- 下载的配置被视为不受信任的输入：客户端用白名单重建配置（仅本地回环入站、一个已知协议的出站代理、经过验证的阻止规则），从不信任配置内的端口。
- VPN 流量由第三方服务器承载。Veloce 并不运营列表中的所有服务器，无法保证运营商的日志策略。
- 服务器配置包含连接凭据；它们写入用户配置文件中的临时文件，隧道停止时删除。
- 断开连接总是清除系统代理。如果应用在连接期间崩溃，下次启动会检测指向死端口的孤儿代理并自动清除。
- 桌面窗口中强制执行严格的 CSP（`tauri.conf.json` 中的 `csp`）。
- 本仓库不提交任何签名密钥或令牌，CI 若发现会失败。请参阅 [SECURITY.md](SECURITY.md)。

---

## 从源码构建

### 先决条件

- Node.js 20+ 和 npm
- [Rust](https://www.rust-lang.org/tools/install)（稳定版，Windows 上为 MSVC 工具链）
- Tauri v1 Windows 先决条件（带 C++ 工作负载的 Visual Studio Build Tools、WebView2 运行时）

### 1. 扩展

```bash
npm install
npm run build:ext          # → dist-extension/
npm run check:extension-id # prints the ID derived from the signing key
```

`build:ext` 从签名密钥派生扩展 ID，将其固定在
`dist-extension/manifest.json`（`key`）中，并记录到
`dist-extension/.extension-id`。首次运行时会生成新密钥并被 git 忽略。要复用特定密钥
（例如你的用户已经安装的密钥），将其放在仓库根目录的
`veloce-extension-key.pem`。

### 2. Xray 运行时

桌面应用和原生宿主将 `xray.exe` 作为捆绑资源运行。它
未提交；请自行将其放入 `src-tauri/binaries/`（从
[Xray-core 发布时间](https://github.com/XTLS/Xray-core/releases)下载）：

```bash
cp xray.exe <repo>/src-tauri/binaries/
# geoip.dat and geosite.dat are committed; replace them if you want newer maps
```

原生消息宿主由本仓库源码构建：

```bash
npm run native-host        # → src-tauri/binaries/veloce-native-host.exe
```

### 3. 开发模式运行

```bash
npm run dev:desktop     # Tauri window with hot reload (Vite on 127.0.0.1:1420)
npm run dev:ext         # extension dev server (Vite on 127.0.0.1:5173)
```

### 4. 构建安装程序

```bash
npm run build:desktop   # build:ext → frontend → native host → `tauri build`
                        # → MSI and NSIS in src-tauri/target/release/bundle/
```

`npm run build:desktop` 读取 `dist-extension/.extension-id`，通过
`VITE_EXTENSION_ID` 将其传递给前端构建，确保原生消息注册
始终与你发布的扩展匹配。如果尚未运行 `build:ext`，应用
仍可构建，但原生消息注册会被跳过并发出警告。

`src-tauri/binaries/` 下除 Xray 地理数据文件外不提交任何内容：
Xray 本身由上述步骤提供，原生宿主由本仓库源码构建。

---

## 平台支持

| | Windows | macOS | Linux |
|---|---|---|---|
| 桌面应用 | ✅ 通过注册表实现系统代理 | 🚧 需要 `networksetup` | 🚧 需要 `gsettings`/`nmcli` |
| 扩展 | ✅ Chrome / Edge | ✅ Chrome / Edge | ✅ Chrome / Edge |

代理层位于 `src-tauri/src/main.rs` 的 `win_proxy` 模块中；添加平台意味着
为其实现 `enable`/`disable`/`is_active`，并移除
`not(target_os = "windows")` 的存根。

---

## 发布流程

1. 更新 `package.json`、`src-tauri/tauri.conf.json` 和 `src-tauri/Cargo.toml` 中的 `version`，然后更新 [CHANGELOG.md](CHANGELOG.md)。
2. 提交，然后打标签：`git tag -a v1.0.0 -m "v1.0.0"`。
3. 推送标签：`git push origin v1.0.0`。

[`.github/workflows/release.yml`](.github/workflows/release.yml) 随后构建并
附加到 GitHub 发布：

| 资产 | 内容 |
|---|---|
| `veloce-vpn_<version>_x64_en-US.msi` | Windows MSI 安装程序（WiX） |
| `veloce-vpn_<version>_x64-setup.exe` | Windows NSIS 安装程序 |
| `veloce-extension.zip` | 已解压的 MV3 扩展 |
| `SHA256SUMS.txt` | 上述每个资产的哈希 |

Linux 作业仍构建 `.deb` 和 AppImage 构件，但它们**不**
附加到发布：代理层仅限 Windows，因此那些包能安装和启动却永远不会建立隧道。该作业为
`continue-on-error`，不会阻塞发布。

Windows 作业需要 Xray 运行时（见
[从源码构建](#从源码构建)）。它在 `prepare` 步骤中
（`scripts/prepare-sidecar.mjs`）从一个 zip 归档中获取：

1. 将 **`xray.exe`**（可选附带新的 `geoip.dat`/`geosite.dat`）打包为 zip，并
   作为发布资产上传到 `xray-v<version>` 标签上。这样保持了一个稳定的公共
   HTTPS URL，且无需额外密钥：

   ```powershell
   Compress-Archive -Path xray.exe -DestinationPath veloce-xray-1.1.0.zip -Force
   gh release create xray-v1.1.0 veloce-xray-1.1.0.zip \
     --title "Xray runtime v1.1.0" --notes "Xray binary for the desktop installer."
   ```

2. 添加仓库**变量** `VELOCE_XRAY_ARTIFACT`，值为该 URL：

   ```bash
   gh variable set VELOCE_XRAY_ARTIFACT -R Cadman021/VeloceVpn-desktop \
     -b https://github.com/Cadman021/VeloceVpn-desktop/releases/download/xray-v1.1.0/veloce-xray-1.1.0.zip
   ```

普通的存储桶或静态主机同样可行——任何通过 HTTPS 提供该 zip 的地方都可以。对于*私有*资产，将令牌放在 `VELOCE_SIDECAR_TOKEN` 中
（`GITHUB_TOKEN` 是回退）。旧的变量名 `VELOCE_SIDECAR_ARTIFACT`
仍然受支持。若未设置 `VELOCE_XRAY_ARTIFACT`，该作业会记录
警告并发布仅外壳的安装程序，因此缺少构件永远不会
悄无声息。

本地运行同一脚本时可指向某个文件夹：

```powershell
$env:VELOCE_XRAY_DIR="C:\path\to\binaries"
node scripts/prepare-sidecar.mjs
```

### 跨发布的扩展 ID

`VELOCE_EXTENSION_KEY`（仓库**机密**）保存固定
扩展 ID 的 PEM 私钥。设置了它，每次发布都使用相同 ID，用户
保留已安装的扩展。不设置时，每次运行都会生成一次性密钥，
ID 变化，摘要中会打印警告。

生成并安装新密钥：

```bash
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out veloce-extension-key.pem
npm run check:extension-id                          # e.g. ebgi…pnb
gh secret set VELOCE_EXTENSION_KEY -R Cadman021/VeloceVpn-desktop < veloce-extension-key.pem
```

该命令打印的 ID 就是应发布在发布说明中的 ID。

---

## 相关项目

- [Veloce VPN for Android](https://github.com/Cadman021/VeloceVpn-android) — 带 TUN 模式和分流隧道的 Flutter 客户端
- Veloce 后端 — 一个定时流水线，抓取、健康检查，并将签名的 Xray 配置作为静态文件发布到 GitHub Pages / Cloudflare Pages

---

## 许可证

根据 **GNU Affero 通用公共许可证 v3.0**
（[LICENSE](LICENSE)）发布——与 Android 客户端相同的许可证。

Veloce 捆绑或启动以下第三方组件：

| 组件 | 许可证 |
|---|---|
| [Xray-core](https://github.com/XTLS/Xray-core) | MPL-2.0 |
| [Tauri](https://github.com/tauri-apps/tauri) | Apache-2.0 / MIT |
| [React](https://github.com/facebook/react) | MIT |

Xray 二进制文件**不**随本仓库分发；请按上述步骤自行提供。

---

<p align="center">
  由 <a href="https://github.com/Cadman021">Cadman</a> 构建
</p>
