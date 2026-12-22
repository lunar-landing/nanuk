# Nanuk 发版脚本：版本同步 → 前端构建 → 签名打包 NSIS → 发 GitHub Release → 刷新更新清单 → 推送
# 用法：
#   .\scripts\release.ps1 -Version 0.4.0 -Notes "修复若干问题"          # 全流程（需 env:GITHUB_TOKEN）
#   .\scripts\release.ps1 -Version 0.4.0 -Notes "..." -SkipPublish      # 只构建到本地，不发布
# 前置：
#   GitHub 令牌（env:GITHUB_TOKEN 或 -Token，权限含 contents 读写）；
#   签名私钥 C:\Users\85408\.nanuk-keys\nanuk.key（丢失则历史装包版无法再升级，务必备份）。
# 货架口径（REL-01 已拍板）：GitHub 单货架；Gitee 仅作为已装 0.1.x 客户端的 raw 价签端点保留。
param(
  [Parameter(Mandatory = $true)][string]$Version,
  [string]$Notes = "",
  [string]$Token = $env:GITHUB_TOKEN,
  [string]$KeyPath = "C:\Users\85408\.nanuk-keys\nanuk.key",
  [switch]$SkipUiBuild,
  [switch]$SkipPublish,
  # 单远端发布：跳过 Gitee push 与 Gitee raw 校验（GitHub 单远端发版用）
  [switch]$SkipGitee
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$tauriDir = Join-Path $root 'desktop\pharos-desktop\src-tauri'
$tag = "v$Version"
$org = 'lunar-landing'
$giteeOrg = 'lunarlanding'
$repo = 'nanuk'
$api = "https://api.github.com/repos/$org/$repo"
$ghHeaders = @{ Accept = 'application/vnd.github+json'; Authorization = "Bearer $Token" }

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

Write-Host "== 1b/6 Cargo.lock 随动（REL-02：版本 bump 后两个 workspace 的 lock 必改，v0.1.1 实战教训）=="
cargo update -p nanuk --quiet | Out-Null
Push-Location $tauriDir
cargo update -p nanuk -p nanuk-desktop --quiet | Out-Null
Pop-Location
Write-Host '  [ok] 根 + 桌面 Cargo.lock 已随版本同步'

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
$setup = Join-Path $tauriDir "target\release\bundle\nsis\Nanuk_${Version}_x64-setup.exe"
$sig = "$setup.sig"
if (-not (Test-Path $setup)) { throw "未找到安装包产物：$setup" }
if (-not (Test-Path $sig)) { throw "未找到签名文件（TAURI_SIGNING_PRIVATE_KEY 是否生效）：$sig" }
Write-Host "  [ok] $setup ($([math]::Round((Get-Item $setup).Length/1MB,1)) MB)"

if ($SkipPublish) {
  Write-Host '== 跳过发布（-SkipPublish），产物已在本地 =='
  return
}
if (-not $Token) { throw '缺 GITHUB_TOKEN（env 或 -Token 参数）' }

Write-Host "== 4/6 发布 GitHub Release $tag =="
# GitHub release：JSON body（与 Gitee 只认表单编码不同）；已存在（422）则复用
$bodyObj = @{ tag_name = $tag; target_commitish = 'master'; name = "nanuk $tag"; body = $Notes } | ConvertTo-Json
$release = $null
try {
  $release = Invoke-RestMethod -Method Post -Uri "$api/releases" -Headers $ghHeaders `
    -ContentType 'application/json; charset=utf-8' -Body $bodyObj
  Write-Host "  [ok] Release 已创建 id=$($release.id)"
} catch {
  $release = Invoke-RestMethod -Method Get -Uri "$api/releases/tags/$tag" -Headers $ghHeaders
  Write-Host "  [warn] Release 已存在，复用 id=$($release.id)（同名旧附件需先到网页端删除）"
}
$rid = $release.id
$uploadBase = "https://uploads.github.com/repos/$org/$repo/releases/$rid/assets"
foreach ($f in @($setup, $sig)) {
  $name = Split-Path $f -Leaf
  Write-Host "  [up] $name …"
  Invoke-RestMethod -Method Post -Uri "${uploadBase}?name=${name}" `
    -Headers @{ Authorization = "Bearer $Token"; Accept = 'application/vnd.github+json' } `
    -ContentType 'application/octet-stream' -InFile $f -TimeoutSec 600 | Out-Null
  Write-Host "  [ok] $name 已上传"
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
      url       = "https://github.com/$org/$repo/releases/download/$tag/Nanuk_${Version}_x64-setup.exe"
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
  if ($SkipGitee) {
    git -C $root push github master
    Write-Host '  [ok] 已推送 master（仅 github；-SkipGitee 跳过 Gitee）'
  } else {
    git -C $root push origin master
    git -C $root push github master
    Write-Host '  [ok] 已推送 master（origin=Gitee + github 双远端）'
  }
} else {
  Write-Host '  [skip] 清单无变化，无需提交'
}

Write-Host '== 校验：远端清单可读性 =='
# Gitee raw = 已装 0.1.x 桌面壳（更新端点烧的是 Gitee 地址）的价签来源，必须优先验证
if (-not $SkipGitee) {
  $check = Invoke-RestMethod -Method Get -Uri "https://gitee.com/$giteeOrg/$repo/raw/master/updates/latest.json" -MaximumRedirection 5
  Write-Host "  [ok] Gitee raw 端点已伺服 v$($check.version)"
} else {
  Write-Host '  [skip] Gitee raw 校验（-SkipGitee）'
}
$checkGh = Invoke-RestMethod -Method Get -Uri "https://raw.githubusercontent.com/$org/$repo/master/updates/latest.json"
Write-Host "  [ok] GitHub raw 端点已伺服 v$($checkGh.version)"
Write-Host "`n发版完成：$tag。已装旧版的用户将在启动时收到更新提示；新用户从 GitHub 发行版页下载安装包。"
