# dsh-desktop Windows 构建脚本
# 用法（PowerShell）:
#   powershell -ExecutionPolicy Bypass -File scripts/build-windows.ps1
#
# 前置要求:
#   - Rust 工具链 (https://rustup.rs)
#   - WebView2 Runtime（Win10/11 通常已内置;脚本未检测到会提示,但不阻塞构建）
#   - 运行环境: node 在 PATH 中 + deepseek-harness 已构建,路径用 DSH_BIN 环境变量注入

$ErrorActionPreference = "Stop"

function Write-Info { Write-Host "[INFO] " -ForegroundColor Cyan   -NoNewline; Write-Host "$args" }
function Write-Ok   { Write-Host "[OK]   " -ForegroundColor Green  -NoNewline; Write-Host "$args" }
function Write-Warn { Write-Host "[WARN] " -ForegroundColor Yellow -NoNewline; Write-Host "$args" }
function Write-Err  { Write-Host "[ERROR]" -ForegroundColor Red    -NoNewline; Write-Host "$args" }

Write-Host ""
Write-Info "========================================="
Write-Info "  dsh-desktop Windows 构建脚本"
Write-Info "========================================="
Write-Host ""

# ---- 步骤 1/3: 检查 cargo ----
$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargo) {
    Write-Err "未找到 cargo。请先安装 Rust 工具链: https://rustup.rs"
    exit 1
}
Write-Ok "cargo: $($cargo.Source) (rustc $((rustc --version).Split(' ')[1]))"

# ---- 步骤 2/3: 检查 WebView2 Runtime（提示性,不阻塞）----
$wv = Get-ItemProperty "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" -ErrorAction SilentlyContinue
if ($wv) {
    Write-Ok "WebView2 Runtime 已安装 (版本 $($wv.pv))"
} else {
    Write-Warn "未检测到 WebView2 Runtime。目标机器运行本应用需要它: https://developer.microsoft.com/microsoft-edge/webview2/"
}

# ---- 步骤 3/3: 构建 ----
$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$projectDir = Split-Path -Parent $scriptDir
$tauriDir = Join-Path $projectDir "src-tauri"

Push-Location $tauriDir
try {
    Write-Info "cargo build --release ..."
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build 失败 (exit $LASTEXITCODE)" }

    $exe = Join-Path $tauriDir "target\release\dsh-desktop.exe"
    if (-not (Test-Path $exe)) { throw "构建产物不存在: $exe" }
    Write-Ok "构建完成: $exe ($([math]::Round((Get-Item $exe).Length / 1MB, 1)) MB)"

    Write-Host ""
    Write-Info "运行: 直接执行 $exe（需 node 在 PATH 中,且 DSH_BIN 指向本机的 apps/cli/lib/bin.js）"
    Write-Info "示例: `$env:DSH_BIN = 'C:\your\deepseek-harness\apps\cli\lib\bin.js'; & '$exe'"
    Write-Info "分发: 对外发布前需代码签名证书,本机安装后执行:"
    Write-Info "      signtool sign /f cert.pfx /t http://timestamp.digicert.com $exe"
} finally {
    Pop-Location
}