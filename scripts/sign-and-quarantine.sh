#!/bin/bash
# dsh-desktop ad-hoc 签名 + 去隔离脚本
# 用于解决"身份不明的开发者"警告，无需付费开发者账号
# 用法: bash scripts/sign-and-quarantine.sh [app路径]
# 默认路径: 当前目录下的 DeepSeek Harness.app

set -e

# 确定 app 路径
APP_PATH="${1:-DeepSeek Harness.app}"

# 检查 app 是否存在
if [ ! -d "$APP_PATH" ]; then
    echo "❌ 错误: 找不到应用目录: $APP_PATH"
    echo ""
    echo "用法: bash $0 [app路径]"
    echo "默认路径: DeepSeek Harness.app"
    exit 1
fi

echo "🔏 准备签名: $APP_PATH"
echo ""

# 1. 移除隔离属性 (xattr)
echo "步骤 1/2: 移除隔离属性..."
xattr -cr "$APP_PATH" 2>/dev/null || echo "  ⚠️  无可移除的隔离属性"

# 2. Ad-hoc 签名 (codesign)
echo "步骤 2/2: 执行 ad-hoc 签名..."
codesign --force --deep --sign - "$APP_PATH"

echo ""
echo "✅ 完成！应用已签名并移除隔离标记"
echo ""
echo "验证签名:"
codesign --verify --verbose "$APP_PATH"
echo ""
echo "检查隔离属性:"
xattr -l "$APP_PATH" | grep -q "com.apple.quarantine" && echo "⚠️  仍有隔离标记" || echo "✅ 无隔离标记"
