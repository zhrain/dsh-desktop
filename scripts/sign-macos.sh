#!/bin/bash
# dsh-desktop Ad-hoc Signing Script
# 解决"身份不明的开发者"警告，无需付费开发者账号
#
# 用法:
#   bash scripts/sign-macos.sh              # 自动查找构建产物
#   bash scripts/sign-macos.sh path/to.app  # 指定 .app 路径
#
# 功能:
#   1. Ad-hoc 签名 (codesign --sign -)
#   2. 移除隔离标记 (xattr -cr)

set -e

# 颜色输出
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# 打印信息
info() { echo -e "${BLUE}[INFO]${NC} $1"; }
success() { echo -e "${GREEN}[SUCCESS]${NC} $1"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $1"; }
error() { echo -e "${RED}[ERROR]${NC} $1"; }

# 查找 .app 文件
find_app() {
    local app_name="DeepSeek Harness.app"
    local search_paths=(
        "$app_name"
        "src-tauri/target/release/bundle/macos/$app_name"
        "src-tauri/target/release/$app_name"
        "target/release/bundle/macos/$app_name"
        "target/release/$app_name"
    )

    for path in "${search_paths[@]}"; do
        if [ -d "$path" ]; then
            echo "$path"
            return 0
        fi
    done

    return 1
}

# 主逻辑
main() {
    local app_path="${1:-}"

    # 如果未指定路径，自动查找
    if [ -z "$app_path" ]; then
        info "未指定 .app 路径，正在查找..."
        app_path=$(find_app) || {
            error "未找到构建产物。请检查以下位置之一："
            error "  - 项目根目录: DeepSeek Harness.app"
            error "  - src-tauri/target/release/bundle/macos/DeepSeek Harness.app"
            error "或手动指定路径: bash $0 path/to/DeepSeek Harness.app"
            exit 1
        }
        info "找到: $app_path"
    fi

    # 验证路径
    if [ ! -d "$app_path" ]; then
        error "路径不存在: $app_path"
        exit 1
    fi

    info "开始处理: $app_path"
    echo ""

    # 步骤 1: Ad-hoc 签名
    info "步骤 1/2: Ad-hoc 签名..."
    if codesign --force --deep --sign - "$app_path" 2>&1; then
        success "签名完成"
    else
        error "签名失败"
        exit 1
    fi

    echo ""

    # 步骤 2: 移除隔离标记
    info "步骤 2/2: 移除隔离标记..."
    if xattr -cr "$app_path" 2>&1; then
        success "隔离标记已移除"
    else
        warn "移除隔离标记时出现警告（可能原本就没有）"
    fi

    echo ""
    success "✅ 全部完成！"
    echo ""
    info "现在可以双击打开应用，不会再出现'身份不明的开发者'警告"
    info "如需验证签名，运行: codesign --verify --deep --strict '$app_path'"
}

main "$@"
