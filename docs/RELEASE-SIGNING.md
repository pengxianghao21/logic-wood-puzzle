# 发版签名与跨平台分发运维手册（v1.0.0）

本文档为 **Logic Wood Puzzle** 正式发版的跨平台构建、代码签名、公证、校验与静态部署操作指南。本地无正式商业证书时，各平台脚本均支持可复现的 `--dry-run` / `-DryRun` 演练验证。

---

## 1. 版本号对齐与校验和

1. 更新 `Cargo.toml` 的 `[package].version`（如 `1.0.0`），运行 `cargo check --offline` 同步 `Cargo.lock`，确保仅更新本包版本而不漂移第三方 crate。
2. 推送与版本号完全一致的 Git 标签（例如 `v1.0.0`）。`.github/workflows/packaging.yml` 的 `linux-smoke` 任务会自动校验 `tag` 与 `Cargo.toml` 版本一致，不一致则中止发版。
3. 发版作业 `release` 会自动汇集全部平台产物并生成 `SHA256SUMS.txt` 随 Release 一并发布。下载侧校验命令：
   - macOS：`shasum -a 256 -c SHA256SUMS.txt`
   - Linux：`sha256sum -c SHA256SUMS.txt`
   - Windows（PowerShell）：`Get-FileHash <文件> -Algorithm SHA256`

---

## 2. macOS 签名、公证与 Gatekeeper 验收

### 2.1 证书与最小权限配置

- **证书类型**：Apple Developer Program 签发的 `Developer ID Application: <名称> (<TEAMID>)`（导出为 `.p12`，CI 中以 Base64 存入 `APPLE_CERTIFICATE_P12_BASE64`）。
- **最小 Hardened Runtime 权限**：[`packaging/macos/entitlements.plist`](../packaging/macos/entitlements.plist) 为空 `<dict/>`，不申请 JIT、未签名可执行内存、摄像头、麦克风或网络监听权限，符合离线 Metal（`wgpu`/`iced`）+ CoreAudio 播放（`rodio`）桌面应用最小权限原则。
- **Bundle 版本注入**：`scripts/build-macos-app.sh` 会自动从 `Cargo.toml` 同步写入 `CFBundleShortVersionString` 与 `CFBundleVersion`，并支持 `--universal`（`lipo` 合并 `aarch64` + `x86_64`）与 `--skip-build`。

### 2.2 本地干跑演练（无需证书）

```bash
./scripts/package-macos-dmg.sh --dry-run
```

该命令会自动完成：构建 `.app` → 隔离 `HOME` 执行 `--smoke` → ad-hoc 签名并 `codesign --verify --deep --strict --verbose=2` → 打包压缩 UDZO DMG（含 `.app` 与 `/Applications` 软链）→ 只读挂载 DMG 并再次校验签名与隔离 `--smoke` → 干净卸载卷并输出 Gatekeeper 核对清单。

### 2.3 正式签名与公证流程

本机首次配置 `notarytool` 凭证（推荐）：

```bash
xcrun notarytool store-credentials "logic-wood-notary" \
  --apple-id "<apple-id>" \
  --team-id "<10位TeamID>" \
  --password "<App专用密码>"
```

执行正式签名、公证与装订：

```bash
export APPLE_SIGNING_IDENTITY="Developer ID Application: <名称> (<TEAMID>)"
export APPLE_NOTARY_PROFILE="logic-wood-notary"
# 或改用 APPLE_ID / APPLE_TEAM_ID / APPLE_APP_SPECIFIC_PASSWORD
./scripts/package-macos-dmg.sh
```

脚本按序执行：
1. `codesign --force --deep --options runtime --timestamp --entitlements packaging/macos/entitlements.plist` 签名 `.app` 并严格验签；
2. 生成 `target/release/bundle/dmg/Logic-Wood-Puzzle-<version>-<arch>.dmg` 并对 `.dmg` 本身签名；
3. `xcrun notarytool submit <dmg> --wait` 提交苹果公证服务；
4. `xcrun stapler staple` 与 `xcrun stapler validate` 分别为 `.app` 和 `.dmg` 装订离线票据；
5. 挂载 `.dmg` 执行隔离 `HOME` 的 `--smoke` 测试后干净卸载。

### 2.4 Gatekeeper 上线核对清单

发版前在干净 macOS 机器（或已移除隔离属性前的下载文件）确认以下 4 条全部通过：

- [ ] `codesign --verify --deep --strict --verbose=2 "Logic Wood Puzzle.app"` 返回 `valid on disk` 与 `satisfies its Designated Requirement`
- [ ] `xcrun stapler validate "Logic-Wood-Puzzle-1.0.0-<arch>.dmg"` 返回 `The validate action worked!`
- [ ] `spctl --assess --type execute --verbose=4 "Logic Wood Puzzle.app"` 返回 `accepted` 且 `source=Notarized Developer ID`
- [ ] 双击 `.dmg` 拖入 `/Applications` 后直接打开，无「无法验证开发者」或「已损坏」弹窗，且读写 `~/Library/Application Support/logic-wood-puzzle/` 正常

---

## 3. Windows 安装包与 Authenticode 签名

### 3.1 静态 CRT 与安装程序

- 编译时启用 `RUSTFLAGS="-C target-feature=+crt-static"`，静态链接 MSVC 运行时，玩家无需额外安装 VC++ Redistributable。
- **NSIS 安装包**（默认 CI 产出）：[`packaging/windows/installer.nsi`](../packaging/windows/installer.nsi)
  ```powershell
  makensis -DAPP_VERSION=1.0.0 packaging/windows/installer.nsi
  ```
  内嵌多分辨率 `assets/icon.ico`，注册 64 位 `Program Files` 安装目录、开始菜单快捷方式、可选桌面快捷方式与「添加或删除程序」信息。
- **WiX v4 MSI 安装包**（企业静默分发备选）：[`packaging/windows/logic-wood-puzzle.wxs`](../packaging/windows/logic-wood-puzzle.wxs)，固定 `UpgradeCode="8F2B4D6E-9A1C-4E7B-B3D2-5C8A1F6E4B90"` 与 `MajorUpgrade` 升级规则：
  ```powershell
  wix build packaging/windows/logic-wood-puzzle.wxs -d AppVersion=1.0.0 -d BinaryPath=target/release/logic-wood-puzzle.exe -d RepoRoot=. -arch x64 -o target/release/Logic-Wood-Puzzle-1.0.0-x86_64.msi
  ```
- **用户存档保护承诺**：NSIS 与 WiX 均**显式保留 `%APPDATA%\logic-wood-puzzle`**，覆盖升级或卸载程序绝不删除玩家的工坊印章、设置、自定义蓝图与外部推箱关卡包。

### 3.2 `scripts/sign-windows.ps1` 双后端签名

支持两种生产后端与本地 `-DryRun` 模式（须先签主程序 `.exe`，再打包安装器，最后签安装器 `setup.exe`）：

1. **Azure Trusted Signing（推荐，免本地私钥管理且快速建立 SmartScreen 信誉）**：
   配置环境变量 `AZURE_TRUSTED_SIGNING_ENDPOINT`、`AZURE_TRUSTED_SIGNING_ACCOUNT`、`AZURE_TRUSTED_SIGNING_CERT_PROFILE`（并安装 `TrustedSigning` 模块与配置 Azure OIDC / 服务主体），运行：
   ```powershell
   pwsh -File scripts/sign-windows.ps1 -Mode trusted-signing -Files target/release/logic-wood-puzzle.exe
   ```
2. **传统 EV/OV 证书（`signtool.exe` + RFC 3161 时间戳）**：
   支持 `WINDOWS_PFX_PATH` / `WINDOWS_PFX_BASE64` + `WINDOWS_PFX_PASSWORD`，或本机证书库 `WINDOWS_CERT_THUMBPRINT`。默认使用 SHA-256 摘要与 DigiCert RFC 3161 时间戳（`http://timestamp.digicert.com`），超时自动回退 Sectigo（`http://timestamp.sectigo.com`）。
3. **本地干跑验证**：
   ```powershell
   pwsh -File scripts/sign-windows.ps1 -Files target/release/logic-wood-puzzle.exe -DryRun
   ```
4. **验签命令**：`signtool.exe verify /pa /v Logic-Wood-Puzzle-1.0.0-x86_64-setup.exe`，同时确认 `Get-AuthenticodeSignature` 返回 `Status = Valid`。

---

## 4. Linux 跨发行版分发与 CJK 字体回退

- **图标与桌面元数据**：
  - 6 档 hicolor PNG（`16x16`、`32x32`、`48x48`、`128x128`、`256x256`、`512x512`）位于 `assets/icons/hicolor/`，配合矢量 `assets/icon.svg`。
  - `assets/logic-wood-puzzle.desktop` 包含 4 款游戏关键词与 `StartupWMClass=logic-wood-puzzle`，CI 通过 `desktop-file-validate` 校验。
- **Debian / Ubuntu（`.deb`）**：
  - `Cargo.toml` `[package.metadata.deb]` 打包二进制、全部 6 档 PNG + SVG、`.desktop`、`LICENSE`、`README.md`，并声明 `Recommends: fonts-noto-cjk`。
  - 检验：`dpkg-deb -c target/debian/logic-wood-puzzle.deb` 与 `dpkg-deb --field target/debian/logic-wood-puzzle.deb Recommends`。
- **通用 AppImage**：
  - 运行 `./scripts/build-linux-appimage.sh`；脚本固定 `linuxdeploy` 版本（`1-alpha-20251107-1`）并强制核对 SHA-256，杜绝可变 `continuous` 标签供应链风险，打包前后均在隔离 `HOME`/`XDG_CONFIG_HOME` 下执行 `--smoke`。
- **Fedora / openSUSE（`.rpm`）**：
  - CI 通过 `fpm` 复用 `.deb` 产物转换为 `.rpm` 并映射原生依赖（`alsa-lib`、`mesa-vulkan-drivers`、`vulkan-loader`、`libwayland-client`、`libxkbcommon` 等）。
- **CJK 字体缺失优雅回退**：
  - 程序启动时按顺序探测 `NotoSansCJK-Regular.ttc`、`DroidSansFallbackFull.ttf`、`wqy-zenhei.ttc`。若最小化 Linux 桌面未安装任何 CJK 字体（例如安装 `.deb` 时显式加 `--no-install-recommends` 或运行 AppImage），应用自动将界面回退至完整英文排版，避免出现豆腐块（`□`）；安装 `fonts-noto-cjk`（Debian/Ubuntu）或 `google-noto-sans-cjk-ttc-fonts`（Fedora）即可立即启用简体中文。

---

## 6. 发版前视觉、文档与双语一致性验收用例（L3 Release Test Cases）

> **治理定位**：以下用例用于防止「文案升级了、截图停在旧版本」「英文 README 混贴中文截图」「品牌名/快捷键跨文档漂移」等面向用户的发布级回归。
> 机械化检查由 L1 单测（`bilingual_readme_screenshots_logo_and_user_guide_stay_in_sync`）与 `scripts/web-e2e.py` 在每次 PR 拦截；**肉眼审图与截图刷新作为 L3 发版门禁在每次打 `v*` Tag 前强制执行一次**。

| 用例编号 | 验收项 | 执行步骤与通过标准（Pass Criteria） | 触发时机 |
|---|---|---|---|
| **TC-REL-01** | **双语 README 截图语言严格匹配** | 逐张肉眼检查 `README.md` 引用的 `assets/screenshots/en/*.png`（8 张）与 `README.zh-CN.md` 引用的 `assets/screenshots/*.png`（8 张）：英文套 0 处中文 UI/标题栏残留；中文套 0 处未翻译英文界面残留。 | 每次打 `v*` Tag 前（L3）+ L1 路径/存在性自动检查 |
| **TC-REL-02** | **截图内容与最新实机功能同步（无隔代旧图）** | 核对两套 8 张截图全部来自当前待发布版本的隔离 `HOME` 实机截屏：核查游戏卡片总数（4 款）、关卡通关总数（`0/25`、`0/4`、`0/54`、`0/18`）、最新快捷键提示（如 `Shift+R` 而非旧 `R`）、拼图手中预览/木缝、数独数字剩余数、Web 顶栏 `/ 15` 印章册入口与方形图标无压扁。 | 每次涉及 UI/快捷键/新增游戏的 `v*` 发版前（L3） |
| **TC-REL-03** | **在线试玩默认语言与入口参数对齐** | 在无缓存浏览器分别打开 `?lang=en`（英文 README 链接）与 `?lang=zh`（中文 README 链接），以及英语系统语言无参访问：确认页面文案、`document.title`、顶栏印章按钮均匹配目标语言且 0 报错。 | 每次 PR（L1 `web-e2e.py` 自动覆盖）+ 发版前线上 HTTPS 复测（L3） |
| **TC-REL-04** | **品牌资产与图标比例完好** | 检查 `assets/logo.svg`（包含全部已上线游戏名称）、`assets/icon.svg`（1:1 方形图标用于 Web favicon / 顶栏 32×32 / 桌面 `.icns`/`.ico`）、无横幅压扁或豆腐块。 | 每次 PR（L1 单测 + E2E 自动覆盖）+ 发版前人工目检（L3） |
| **TC-REL-05** | **核心面向用户文档时效性** | 核对 `README.md`、`README.zh-CN.md`、`docs/user-guide.md` 的版本号、游戏数量、快捷键表、单测与包体数据与实测一致，无已退役的旧特性描述（如旧版「敬请期待」「5 步教程」「暗木工坊」），品牌中文名全仓统一为「逻辑木拼」。 | 每次 PR（L1 关键字哨兵单测）+ 每次打 `v*` Tag 前人工复核（L3） |

---

## 5. Web / WASM 试玩 Demo 静态部署

1. **本地构建与预算门禁**：
   ```bash
   ./scripts/build-web-demo.sh
   ```
   产出完全离线、零外部 CDN/字体依赖的静态站点目录 `web/dist/`，并自动校验：`logic_wood_wasm.wasm` gzip 后 `< 120 KB`、核心壳 + WASM gzip 后 `< 250 KB`。
2. **本地预览**：
   ```bash
   python3 -m http.server -d web/dist 8080
   ```
3. **线上静态托管**：
   - 将 CI 产物 `logic-wood-puzzle-web-demo.tar.gz` 解压至 GitHub Pages、Cloudflare Pages、Netlify 或任意静态 Nginx 根目录即可，无需任何后端接口或数据库。
   - **Nginx MIME 核对**：确保 `.wasm` 返回 `Content-Type: application/wasm`（现代 Nginx 默认已支持；若自定义 `types` 块请显式加入 `application/wasm wasm;`），并建议开启 `gzip` / `brotli` 压缩以获得最快首屏加载。

---

## 6. GitHub Actions Secrets 速查表

未配置签名 Secrets 时，`packaging.yml` 会自动回落到安全干跑模式（macOS ad-hoc DMG、Windows `-DryRun` 校验），确保 PR 与日常 `main` 推送持续验证打包链路；仅在 `v*` 标签且配置对应 Secrets 时启用正式签名与公证。

| 平台 | Secret 名称 | 说明 |
| :--- | :--- | :--- |
| macOS | `APPLE_CERTIFICATE_P12_BASE64` | Developer ID Application `.p12` 的 Base64 编码 |
| macOS | `APPLE_CERTIFICATE_PASSWORD` | `.p12` 导出密码 |
| macOS | `APPLE_SIGNING_IDENTITY` | 证书完整名称，如 `Developer ID Application: Name (TEAMID)` |
| macOS | `APPLE_ID` | 公证用 Apple ID 邮箱 |
| macOS | `APPLE_TEAM_ID` | 10 位 Apple Developer Team ID |
| macOS | `APPLE_APP_SPECIFIC_PASSWORD` | Apple ID 生成的 App 专用密码 |
| Windows（方式 A） | `AZURE_TRUSTED_SIGNING_ENDPOINT` | Azure Trusted Signing 区域端点 URL |
| Windows（方式 A） | `AZURE_TRUSTED_SIGNING_ACCOUNT` | Trusted Signing 账户名 |
| Windows（方式 A） | `AZURE_TRUSTED_SIGNING_CERT_PROFILE` | 证书配置文件名 |
| Windows（方式 B） | `WINDOWS_PFX_BASE64` | 代码签名 `.pfx` 的 Base64 编码 |
| Windows（方式 B） | `WINDOWS_PFX_PASSWORD` | `.pfx` 导出密码 |
| Windows（方式 C） | `WINDOWS_CERT_THUMBPRINT` | 自托管 Runner 证书库中的 SHA-1 指纹 |
