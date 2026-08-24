#!/bin/bash
# dsh-desktop Linux 构建脚本
#
# 前置依赖（Ubuntu/Debian）:
#   sudo apt install libwebkit2gtk-4.1-dev build-essential \
#     libappindicator3-dev librsvg2-dev patchelf
# Fedora/RHEL:
#   sudo dnf install webkit2gtk4.1-devel gtk3-devel \
#     libappindicator-gtk3-devel librsvg2-devel patchelf
#
# 用法: bash scripts/build-linux.sh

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

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"
TAURI_DIR="$PROJECT_DIR/src-tauri"

echo ""
info "========================================="
info "  dsh-desktop Linux 构建脚本"
info "========================================="
echo ""

# 步骤 1/3: 检查 WebKitGTK（Tauri 2 必需）
info "步骤 1/3: 检查系统依赖..."
if ! pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
    error "缺少 webkit2gtk-4.1（Tauri 必需）"
    echo ""
    warn "Ubuntu/Debian 安装:"
    info "  sudo apt install libwebkit2gtk-4.1-dev build-essential libappindicator3-dev librsvg2-dev patchelf"
    warn "Fedora/RHEL 安装:"
    info "  sudo dnf install webkit2gtk4.1-devel gtk3-devel libappindicator-gtk3-devel librsvg2-devel patchelf"
    echo ""
    error "安装后重新运行本脚本"
    exit 1
fi
success "webkit2gtk-4.1 已安装 ($(pkg-config --modversion webkit2gtk-4.1))"

# 步骤 2/3: 检查 cargo
info "步骤 2/3: 检查 cargo..."
if ! command -v cargo >/dev/null 2>&1; then
    error "未找到 cargo，请先安装 Rust 工具链: https://rustup.rs"
    exit 1
fi
success "cargo: $(command -v cargo)"

# 步骤 3/3: 构建
info "步骤 3/3: cargo build --release ..."
cd "$TAURI_DIR"
cargo build --release

BIN_PATH="$TAURI_DIR/target/release/dsh-desktop"
if [ ! -f "$BIN_PATH" ]; then
    error "构建失败: 找不到 $BIN_PATH"
    exit 1
fi
success "构建完成: $BIN_PATH ($(du -h "$BIN_PATH" | cut -f1))"

echo ""
info "运行:"
info "  DSH_BIN=/path/to/your/deepseek-harness/apps/cli/lib/bin.js $BIN_PATH"
echo ""
info "打包 (.deb / AppImage / rpm): 使用 cargo tauri build（需要安装相应打包工具链，"
info "  参考 https://tauri.app/distribute/）"