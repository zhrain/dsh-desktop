#!/bin/bash
# dsh-desktop macOS 自动构建脚本
# 完整构建流程:清理 → 编译 → 打包 → 签名 → 验证

set -e

# 颜色输出
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

info() { echo -e "${BLUE}[INFO]${NC} $1"; }
success() { echo -e "${GREEN}[SUCCESS]${NC} $1"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $1"; }
error() { echo -e "${RED}[ERROR]${NC} $1"; }

APP_NAME="DeepSeek Harness"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"
TAURI_DIR="$PROJECT_DIR/src-tauri"
APP_PATH="$PROJECT_DIR/$APP_NAME.app"

echo ""
info "========================================="
info "  dsh-desktop macOS 构建脚本"
info "========================================="
echo ""

# 步骤 1: 检查项目结构
info "步骤 1/5: 检查项目结构..."
if [ ! -f "$TAURI_DIR/Cargo.toml" ]; then
    error "找不到 src-tauri/Cargo.toml"
    exit 1
fi

if [ ! -d "$APP_PATH" ]; then
    warn "找不到 $APP_NAME.app,将从模板创建"
fi
echo ""

# 步骤 2: 清理旧的构建产物
info "步骤 2/5: 清理旧的构建产物..."
cd "$TAURI_DIR"
~/.cargo/bin/cargo clean --release 2>/dev/null || true
success "清理完成"
echo ""

# 步骤 3: 编译 release 版本
info "步骤 3/5: 编译 release 版本 (custom-protocol + tray-icon)..."
~/.cargo/bin/cargo build --release --offline
if [ ! -f "target/release/dsh-desktop" ]; then
    error "编译失败:找不到 target/release/dsh-desktop"
    exit 1
fi
success "编译完成"
ls -lh target/release/dsh-desktop
echo ""

# 步骤 4: 复制 binary 到 .app bundle
info "步骤 4/5: 复制 binary 到 .app bundle..."
BINARY_PATH="$TAURI_DIR/target/release/dsh-desktop"
MACOS_PATH="$APP_PATH/Contents/MacOS"

mkdir -p "$MACOS_PATH"
cp "$BINARY_PATH" "$MACOS_PATH/dsh-desktop"
chmod +x "$MACOS_PATH/dsh-desktop"
# 更新 .app 目录的修改时间，让 Finder 显示最新构建时间
touch "$APP_PATH"
success "binary 已复制到 $APP_NAME.app"
echo ""

# 步骤 5: 签名 + 去隔离标记
info "步骤 5/5: 执行 ad-hoc 签名..."
cd "$PROJECT_DIR"
bash scripts/sign-macos.sh "$APP_PATH"
echo ""

# 验证构建结果
info "========================================="
info "  构建验证"
info "========================================="
echo ""

# 检查 binary 是否包含 setApplicationIconImage (应该不包含)
info "检查 dock 图标覆盖代码..."
if strings "$MACOS_PATH/dsh-desktop" | grep -qi "setapplicationiconimage"; then
    warn "binary 中仍包含 setApplicationIconImage (dev 模式)"
else
    success "binary 中无 setApplicationIconImage (production 模式)"
fi
echo ""

# 检查图标资源
info "检查图标资源..."
ICNS_PATH="$APP_PATH/Contents/Resources/icon.icns"
if [ -f "$ICNS_PATH" ]; then
    success "icon.icns 存在 ($(stat -f%z "$ICNS_PATH") bytes)"
else
    error "icon.icns 不存在"
fi
echo ""

# 检查 Info.plist
info "检查 Info.plist..."
if plutil -p "$APP_PATH/Contents/Info.plist" | grep -q "CFBundleIconFile"; then
    ICON_FILE=$(plutil -p "$APP_PATH/Contents/Info.plist" | grep CFBundleIconFile | cut -d'"' -f2)
    success "CFBundleIconFile = $ICON_FILE"
else
    warn "Info.plist 中未找到 CFBundleIconFile"
fi
echo ""

# 验证签名
info "验证签名..."
if codesign --verify --deep --strict "$APP_PATH" 2>&1; then
    success "签名验证通过"
else
    error "签名验证失败"
fi
echo ""

# 检查隔离标记
info "检查隔离标记..."
if xattr -l "$APP_PATH" | grep -q "com.apple.quarantine"; then
    warn "仍有隔离标记"
else
    success "无隔离标记"
fi
echo ""

# 构建完成
success "========================================="
success "  构建完成!"
success "========================================="
echo ""
info "应用路径: $APP_PATH"
info "Binary 大小: $(du -h "$MACOS_PATH/dsh-desktop" | cut -f1)"
echo ""
info "现在可以双击打开应用:"
info "  open \"$APP_PATH\""
echo ""
