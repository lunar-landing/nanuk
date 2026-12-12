# Nanook 发版脚本：版本同步 → 前端构建 → 签名打包 NSIS → 传 Gitee 发行版 → 刷新更新清单 → 推送
# 用法：
#   .\scripts\release.ps1 -Version 0.4.0 -Notes "修复若干问题"          # 全流程（需 env:GITEE_TOKEN）
#   .\scripts\release.ps1 -Version 0.4.0 -Notes "..." -SkipGitee        # 只构建到本地，不发布
# 前置：
#   Gitee 个人访问令牌（env:GITEE_TOKEN 或 -Token，权限含 releases）；
#   签名私钥 C:\Users\85408\.nanook-keys\nanook.key（丢失则历史装包版无法再升级，务必备份）。
param(
  [Parameter(Mandatory = $true)][string]$Version,
  [string]$Notes = "",
  [string]$Token = $env:GITEE_TOKEN,
  [string]$KeyPath = "C:\Users\85408\.nanook-keys\nanook.key",
  [switch]$SkipUiBuild,
  [switch]$SkipGitee
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$tauriDir = Join-Path $root 'desktop\pharos-desktop\src-tauri'
$tag = "v$Version"
$org = 'lunarlanding'
$repo = 'nanook'
$api = "https://gitee.com/api/v5/repos/$org/$repo"

if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "版本号须为 x.y.z 形式：$Version" }
if (-not $SkipGitee -and -not $Token) { throw '缺 GITEE_TOKEN（env 或 -Token 参数）' }
if (-not (Test-Path $KeyPath)) { throw "找不到签名私钥：$KeyPath" }

function Replace-Once($file, $pattern, $replacement, $label) {
  $text = Get-Content -Raw -Encoding UTF8 $file
  $matches = [regex]::Matches($text, $pattern, [System.Text.RegularExpressions.RegexOptions]::Multiline)
  if ($matches.Count -eq 0) { throw "版本同步未命中（$label）：$pattern" }
  $new = [regex]::Replace($text, $pattern, $replacement, [System.Text.RegularExpressions.RegexOptions]::Multiline)
  # 无 BOM 写入（PS5.1 的 Set-Content -Encoding UTF8 带 BOM，会弄坏 JSON 解析）
  [IO.File]::WriteAllText($file, $new)
  Write-Host "  [sync] $label -> $Version"
}

Write-Host "== 1/6 同步版本号 =="
$vv = "`"$Version`""
Replace-Once (Join-Path $root 'Cargo.toml') '^version = "[^"]+"' "version = $vv" '根 Cargo.toml'
Replace-Once (Join-Path $tauriDir 'Cargo.toml') '^version = "[^"]+"' "version = $vv" '桌面 Cargo.toml'
Replace-Once (Join-Path $tauriDir 'tauri.conf.json') '"version": "[^"]+"' "`"version`": $vv" 'tauri.conf.json'
Replace-Once (Join-Path $root 'ui\src\components\SettingsPage.vue') "APP_VERSION = '[^']+'" "APP_VERSION = '$Version'" '设置页版本徽章'

Write-Host "== 2/6 构建前端（ui/dist）=="
if (-not $SkipUiBuild) {
  Push-Location (Join-Path $root 'ui')
  npm run build
  if ($LASTEXITCODE -ne 0) { Pop-Location; throw '前端构建失败' }
  Pop-Location
} else { Write-Host '  跳过（-SkipUiBuild）' }

Write-Host "== 3/6 签名打包 NSIS（MSVC 工具链）=="
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-msvc'
$env:TAURI_SIGNING_PRIVATE_KEY = $KeyPath
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''
Push-Location $tauriDir
node "$root\ui\node_modules\@tauri-apps\cli\tauri.js" build --bundles nsis
if ($LASTEXITCODE -ne 0) { Pop-Location; throw 'tauri build 失败' }
Pop-Location
$setup = Join-Path $tauriDir "target\release\bundle\nsis\Nanook_${Version}_x64-setup.exe"
$sig = "$setup.sig"
if (-not (Test-Path $setup)) { throw "未找到安装包产物：$setup" }
if (-not (Test-Path $sig)) { throw "未找到签名文件（TAURI_SIGNING_PRIVATE_KEY 是否生效）：$sig" }
Write-Host "  [ok] $setup ($([math]::Round((Get-Item $setup).Length/1MB,1)) MB)"

if ($SkipGitee) {
  Write-Host '== 跳过发布（-SkipGitee），产物已在本地 =='
  return
}

Write-Host "== 4/6 发布 Gitee 发行版 $tag =="
# Gitee release 接口只认表单编码（JSON body 会丢 name/body），access_token 走查询参数
function New-Release {
  $body = "tag_name=$tag&name=Nanook $tag&target_commitish=master&body=$([uri]::EscapeDataString($Notes))&prerelease=false"
  Invoke-RestMethod -Method Post -Uri "$api/releases?access_token=$Token" -Body $body -ContentType 'application/x-www-form-urlencoded; charset=utf-8'
}
$release = $null
try {
  $release = New-Release
  Write-Host "  [ok] 发行版已创建 id=$($release.id)"
} catch {
  # 已存在则复用（重复发版 / 打补丁场景）
  $release = Invoke-RestMethod -Method Get -Uri "$api/releases/tags/$tag"
  Write-Host "  [warn] 发行版已存在，复用 id=$($release.id)（旧附件会残留，可到网页端清理）"
}
$rid = $release.id
foreach ($f in @($setup, $sig)) {
  Write-Host "  [up] $(Split-Path $f -Leaf) …"
  curl.exe -sS -X POST -H "Accept: application/json" `
    -F "file=@`"$f`"" `
    "$api/releases/$rid/attach_files?access_token=$Token" | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "附件上传失败：$f" }
}

Write-Host "== 5/6 刷新更新清单（updates/latest.json）=="
$sigText = (Get-Content -Raw $sig).Trim()
$pubDate = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
$manifest = [ordered]@{
  version  = $Version
  notes    = $Notes
  pub_date = $pubDate
  platforms = [ordered]@{
    'windows-x86_64' = [ordered]@{
      signature = $sigText
      url       = "https://gitee.com/$org/$repo/releases/download/$tag/Nanook_${Version}_x64-setup.exe"
    }
  }
}
$manifestPath = Join-Path $root 'updates\latest.json'
$manifestJson = $manifest | ConvertTo-Json -Depth 5
[IO.File]::WriteAllText($manifestPath, $manifestJson)
Write-Host "  [ok] $manifestPath"

Write-Host "== 6/6 提交并推送更新清单 =="
git -C $root add updates/latest.json
$staged = git -C $root diff --cached --numstat -- updates/latest.json
if ($staged) {
  git -C $root commit -m "发版清单：$tag" -- updates/latest.json
  git -C $root push origin master
  Write-Host '  [ok] 已推送 master'
} else {
  Write-Host '  [skip] 清单无变化，无需提交'
}

Write-Host '== 校验：远端清单可读性 =='
$check = Invoke-RestMethod -Method Get -Uri "https://gitee.com/$org/$repo/raw/master/updates/latest.json" -MaximumRedirection 5
Write-Host "  [ok] 端点已伺服 v$($check.version)"
Write-Host "`n发版完成：$tag。已装旧版的用户将在启动时收到更新提示；新用户从发行版页下载安装包。"
