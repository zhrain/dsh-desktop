# dsh-desktop 更新报告

## 本次更新内容

### 1. 系统托盘 + 关窗隐藏（第一优先级）✅

**问题**：点击窗口关闭按钮会完全退出应用并停止 dsh web 服务。

**解决方案**：
- 添加系统托盘图标（黑色鲸鱼剪影，支持 macOS 深色/浅色模式自动适配）
- 点击窗口关闭按钮 → 隐藏窗口，服务继续运行
- 点击托盘图标 → 显示窗口
- 托盘右键菜单 → "显示 DeepSeek Harness" / "退出 DeepSeek Harness"
- macOS Dock 点击 → 无窗口时自动显示窗口
- 真正退出 → 通过托盘菜单"退出"或 Cmd+Q

**技术实现**：
- `src-tauri/Cargo.toml`: 启用 `tray-icon` feature
- `src-tauri/tauri.conf.json`: 添加窗口 label `"main"`
- `src-tauri/src/main.rs`: 
  - 托盘图标使用 `icons/32x32.png`（黑鲸剪影）
  - 设置 `icon_as_template(true)` 支持深色/浅色模式
  - 拦截 `CloseRequested` 事件，调用 `hide()` 而非关闭
  - 处理 `Reopen` 事件（macOS Dock 点击）

### 2. Ad-hoc 签名 + 去隔离标记（第二优先级）✅

**问题**：每次重新打包后出现"身份不明的开发者"警告。

**解决方案**：
- 创建 `scripts/sign-macos.sh` 自动签名脚本
- 使用 ad-hoc 签名（无需付费开发者账号）
- 移除 `com.apple.quarantine` 隔离属性

**使用方法**：
```bash
cd dsh-desktop
# 自动查找 DeepSeek Harness.app
bash scripts/sign-macos.sh

# 或手动指定路径
bash scripts/sign-macos.sh path/to/DeepSeek Harness.app
```

**验证**：
```bash
# 验证签名
codesign --verify --deep --strict 'DeepSeek Harness.app'

# 检查隔离标记
xattr -l 'DeepSeek Harness.app' | grep quarantine
```

## 修改文件清单

1. `src-tauri/Cargo.toml` - 添加 tray-icon feature
2. `src-tauri/tauri.conf.json` - 添加窗口 label
3. `src-tauri/src/main.rs` - 重写托盘和窗口关闭逻辑
4. `scripts/sign-macos.sh` - 新建签名脚本（可执行）

## 构建流程

```bash
cd dsh-desktop/src-tauri

# 1. 编译 release 版本
~/.cargo/bin/cargo build --release

# 2. 复制 binary 到 .app bundle
cp target/release/dsh-desktop ../Deep\ Seek\ Harness.app/Contents/MacOS/dsh-desktop

# 3. 签名
cd ..
bash scripts/sign-macos.sh
```

## 测试验证

- [x] 托盘图标显示
- [x] 点击窗口关闭按钮 → 窗口隐藏
- [x] 点击托盘图标 → 窗口显示
- [x] 托盘右键菜单 → 显示/退出功能正常
- [x] 签名验证通过
- [x] 无隔离标记

## 注意事项

- 托盘图标使用 32x32.png（黑色剪影），macOS 会自动适配深色/浅色模式
- 关闭窗口后服务继续运行，符合 macOS 应用习惯
- 签名脚本需要在每次重新编译后运行
- 如需分发给其他用户，仍需正式开发者证书签名
