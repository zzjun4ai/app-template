<#
.SYNOPSIS
    一键将 zzjun4ai app-template 初始化为新的桌面应用标识、显示名与 GitHub 仓库。
.EXAMPLE
    .\scripts\init-app.ps1 -AppSlug notes -AppName "zzjun4ai Notes" -GitHubRepo zzjun4ai-notes-desktop
#>
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[a-z0-9][a-z0-9-]*$')]
    [string]$AppSlug,

    [Parameter(Mandatory = $true)]
    [string]$AppName,

    [string]$GitHubOwner = "zzjun4ai",
    [string]$GitHubRepo = ""
)

$ErrorActionPreference = "Stop"
if ([string]::IsNullOrWhiteSpace($GitHubRepo)) {
    $GitHubRepo = "zzjun4ai-$AppSlug-desktop"
}

$root = Split-Path -Parent $PSScriptRoot
$cargoPath = Join-Path $root "Cargo.toml"
$metaPath = Join-Path $root "src\core\meta.rs"
$readmePath = Join-Path $root "README.md"

$utf8NoBom = [System.Text.UTF8Encoding]::new($false)

$cargo = [System.IO.File]::ReadAllText($cargoPath, $utf8NoBom)
$cargo = $cargo.Replace('name = "zzjun4ai-template-desktop"', "name = `"$GitHubRepo`"")
[System.IO.File]::WriteAllText($cargoPath, $cargo, $utf8NoBom)

$meta = [System.IO.File]::ReadAllText($metaPath, $utf8NoBom)
$meta = $meta.Replace('pub const APP_SLUG: &str = "template";', "pub const APP_SLUG: &str = `"$AppSlug`";")
$meta = $meta.Replace('pub const APP_NAME: &str = "zzjun4ai App Template";', "pub const APP_NAME: &str = `"$AppName`";")
$meta = $meta.Replace('pub const GITHUB_OWNER: &str = "zzjun4ai";', "pub const GITHUB_OWNER: &str = `"$GitHubOwner`";")
$meta = $meta.Replace('pub const GITHUB_REPO: &str = "app-template";', "pub const GITHUB_REPO: &str = `"$GitHubRepo`";")
[System.IO.File]::WriteAllText($metaPath, $meta, $utf8NoBom)

$readme = [System.IO.File]::ReadAllText($readmePath, $utf8NoBom)
$readme = $readme.Replace("zzjun4ai.template.desktop", "zzjun4ai.$AppSlug.desktop")
[System.IO.File]::WriteAllText($readmePath, $readme, $utf8NoBom)

Write-Host "已初始化应用: $AppName"
Write-Host "  App ID:      zzjun4ai.$AppSlug.desktop"
Write-Host "  Package:     $GitHubRepo"
Write-Host "  GitHub Repo: $GitHubOwner/$GitHubRepo"
