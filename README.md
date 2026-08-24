# dsh-desktop — DeepSeek Harness 桌面壳

基于 **Tauri 2** 的 macOS 桌面壳，把 [deepseek-ai/deepseek-harness](https://github.com/deepseek-ai/deepseek-harness) 的 `dsh web`（Web UI，默认 3080 端口）包装成原生桌面应用：托盘常驻、关窗隐藏、随启随用。

不需要浏览器标签页，也不需要每次手动起命令行——桌面 App 帮你拉起/复用 `dsh web` 服务，关掉窗口服务照常运行。

## 特性

- 🖥️ **原生窗口**：1200×800 webview 加载 `http://127.0.0.1:3080`
- 🍎 **系统托盘常驻**：黑鲸剪影图标（macOS 深色/浅色模式自动适配）
- 🪟 **关窗 ≠ 退出**：点击关闭按钮只隐藏窗口，`dsh web` 服务继续运行
- 🖱️ **多入口唤起窗口**：托盘左键 / 托盘菜单「显示 DeepSeek Harness」/ 点击 Dock 图标
- 🔄 **端口复用**：启动时若 3080 已有服务（如手动起的 `dsh web`）则直接复用，不重复拉起子进程
- 🧹 **进程回收**：真正退出（托盘「退出」或 Cmd+Q）时自动 kill 自己拉起的 `dsh web` 子进程
- 🔍 **node 智能解析**：PATH 优先，回退到已知 nvm 绝对路径——从 Finder/Dock 启动也能找到 node
- 🔏 **免证书签名**：内置 ad-hoc 签名脚本，重编译后不再弹「身份不明的开发者」

## 工作原理

```
┌─────────────────────────────────────────────┐
│  dsh-desktop (Tauri 2)                      │
│                                             │
│  启动 setup():                              │
│    1. 检查 127.0.0.1:3080 是否已就绪 ──┐    │
│       ├── 已就绪 → 复用，不拉子进程    │    │
│       └── 未就绪 → spawn:              │    │
│           node <DSH_BIN> web --no-open │◄───┘
│    2. 轮询等待端口就绪（最多 15s）            │
│    3. 创建系统托盘                            │
│                                             │
│  运行时事件:                                 │
│    · 窗口 CloseRequested → hide()（不退出）  │
│    · Dock/托盘点击 → show() + set_focus()    │
│    · App Exit → kill 子进程                  │
└─────────────────────────────────────────────┘
```

核心逻辑都在 `src-tauri/src/main.rs`：

- `port_ready()`：TCP 探测 3080，决定「复用」还是「拉起」
- `which_node()`：`which node` → nvm 绝对路径兜底
- `DSH_BIN`：`dsh` CLI 入口脚本路径，**默认写死为本机 checkout 路径**，可用 `DSH_BIN` 环境变量覆盖（见「配置」）
- 窗口关闭用 `api.prevent_close()` 拦截 + `hide()`

## 目录结构

```
dsh-desktop/
├── src-tauri/
│   ├── src/main.rs          # 全部 Rust 逻辑（拉起服务、托盘、关窗隐藏）
│   ├── tauri.conf.json      # 窗口/打包配置
│   ├── Cargo.toml           # tauri 2 + tray-icon feature
│   └── icons/               # 应用图标（含托盘用的 32x32.png）
├── scripts/
│   ├── build-macos.sh       # macOS 一键构建：清理→编译→拷贝→签名→验证
│   ├── build-windows.ps1    # Windows 构建：检查 cargo/WebView2 → 编译 → exe
│   ├── build-linux.sh       # Linux 构建：依赖检查 → 编译 → binary
│   ├── sign-macos.sh        # ad-hoc 签名 + 去隔离标记
│   └── sign-and-quarantine.sh  # 早期签名脚本（等价功能）
├── dist/index.html          # 前端占位页（重定向到 127.0.0.1:3080）
├── package.json             # 仅声明 @tauri-apps/cli
└── UPDATE_REPORT.md         # 桌面端变更历史
```

## 环境要求

|<span></span>| macOS | Windows | Linux |
|---|------|---------|-------|
| 系统 | 10.15+ | 10/11（需 WebView2 Runtime，通常已内置） | 常见发行版 + WebKitGTK 4.1 安装包 |
| Rust | ✅ | ✅（rustup） | ✅（rustup） |
| node | PATH 或 nvm | PATH | PATH |
| deepseek-harness | 已克隆构建，路径应匹配 `DSH_BIN`（见「配置」） | 同左 | 同左 |

## 构建与运行

### macOS

**一键脚本（推荐）：**

```bash
cd dsh-desktop
bash scripts/build-macos.sh
open "DeepSeek Harness.app"
```

脚本会自动完成：清理 → `cargo build --release` → 拷贝 binary 到 `.app` → ad-hoc 签名 → 签名/图标/隔离标记验证。

**手动分步：**

```bash
# 1. 编译 release
cd src-tauri
~/.cargo/bin/cargo build --release

# 2. 拷贝 binary 到 .app bundle
cp target/release/dsh-desktop "../DeepSeek Harness.app/Contents/MacOS/dsh-desktop"

# 3. 签名 + 去隔离标记（每次重编译后必做，否则 "身份不明的开发者"）
cd ..
bash scripts/sign-macos.sh
```

### Windows

```powershell
cd dsh-desktop
powershell -ExecutionPolicy Bypass -File scripts/build-windows.ps1
```

脚本检查 cargo / WebView2 → `cargo build --release` → 产出 `src-tauri\target\release\dsh-desktop.exe`。运行前确保 node 在 PATH 中，并用 `DSH_BIN` 指定本机 dsh 入口：

```powershell
$env:DSH_BIN = "C:\your\deepseek-harness\apps\cli\lib\bin.js"
.\src-tauri\target\release\dsh-desktop.exe
```

对外分发需要代码签名证书（`signtool sign`），脚本末尾有示例。

### Linux

先装系统依赖（脚本检测到缺失会给出对应发行版命令）：

```bash
# Ubuntu/Debian
sudo apt install libwebkit2gtk-4.1-dev build-essential \
  libappindicator3-dev librsvg2-dev patchelf

cd dsh-desktop && bash scripts/build-linux.sh
```

产物为 `src-tauri/target/release/dsh-desktop`：

```bash
DSH_BIN=/path/to/your/deepseek-harness/apps/cli/lib/bin.js ./src-tauri/target/release/dsh-desktop
```

需要 .deb/AppImage/rpm 等安装包时用 `cargo tauri build`（需另装对应打包工具链）。

### 日常使用

直接双击 `DeepSeek Harness.app`（或 `open "DeepSeek Harness.app"`）即可：

1. App 检测 3080 端口——已有旧 `dsh web` 服务则复用，没有则自动拉起
2. 窗口加载 Web UI，托盘图标常驻
3. 关窗 = 隐藏（服务继续）；托盘「退出」或 Cmd+Q = 真正退出

## 上游更新流程

桌面壳**运行时**读取上游 CLI，所以更新上游代码后**只需重启 App**（重新拉起即为新版），无需重编译 Rust：

```bash
cd deepseek-harness
git pull --ff-only origin master && pnpm install && pnpm run build
# 然后退出并重新打开 DeepSeek Harness.app 即可
```

仅当 `main.rs` 本身变更时才需要重编译 + 重新签名。

## 配置

### `DSH_BIN` 环境变量

`dsh` CLI 入口脚本（`apps/cli/lib/bin.js`）的路径。**未设置时回退到内置默认值**（作者机器的 checkout 路径），因此克隆后**默认不能直接跑**，二选一：

```bash
# 方式一：终端启动时注入（推荐，无需改代码）
DSH_BIN=/path/to/your/deepseek-harness/apps/cli/lib/bin.js open "DeepSeek Harness.app"

# 方式二：直接修改 src-tauri/src/main.rs 里的 DSH_BIN 常量默认值
```

> 注意：从 Finder/Dock 双击启动不会读取你在 shell 里 export 的变量；
> 要么用终端 + `open` 注入，要么改源码默认值。设置为空字符串等同于未设置。

## 已知限制

- **Windows/Linux 未真机验证**：脚本按 Tauri 官方流程编写，但作者仅有 macOS 环境，Windows/Linux 构建与运行行为以实际机器为准（欢迎反馈）。
- **重编译后必须重新签名**（macOS 专属）：`codesign` 会随二进制变化失效，忘记签名会触发 Gatekeeper 警告。
- **ad-hoc 签名仅限本机自用**（macOS 专属）：分发他人需正式 Apple 开发者证书；Windows 分发需 `signtool` 代码签名证书。
- **非 macOS 平台的 node 依赖 PATH 解析**：`which_node()` 在 Windows/Linux 直接委托 `Command` 按 PATH 查找 node（`which` 是 macOS 写法），GUI 启动会话 PATH 异常时需修正 PATH 或改代码。
- **托盘图标模板化仅 macOS 生效**：`icon_as_template(true)` 在 Windows/Linux 被忽略，托盘显示原色剪影；Linux 部分桌面环境（GNOME 需 AppIndicator 扩展）不显示系统托盘。
- **`DSH_BIN` 默认值仅 macOS 为真实路径**：Windows/Linux 内置的是占位示例路径，使用前务必用 `DSH_BIN` 环境变量注入或修改 `main.rs` 常量。

## License

个人项目，未声明开源协议。