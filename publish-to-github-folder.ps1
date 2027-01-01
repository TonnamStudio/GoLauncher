$ErrorActionPreference = "Stop"
$SourceDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$GithubDir = "D:\Tonnam Studio\GoLauncher\Github\GoLauncher"

if (-not (Test-Path "$GithubDir\.git")) {
    throw "Git repository not found at $GithubDir"
}

$pkg = Get-Content "$SourceDir\package.json" -Raw | ConvertFrom-Json
$ver = $pkg.version
$setupName = "GoLauncher_${ver}_x64-setup.exe"
$setupSrc = "$SourceDir\release-installer\$setupName"

$buildId = if ($env:GOLAUNCHER_BUILD_ID) { [int64]$env:GOLAUNCHER_BUILD_ID } else { [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() }

$manifest = [ordered]@{
    version      = $ver
    buildId      = $buildId
    title        = "GoLauncher $ver"
    notes        = "GoLauncher $ver official update (GoBoost Hyper-Engine v2: Kernel MMCSS + Hardware GL_KHR_no_error + Oracle GraalVM Enterprise SIMD + Physical Core Isolation)."
    publishedAt  = (Get-Date -Format "yyyy-MM-dd")
    assetName    = $setupName
    installerUrl = "https://raw.githubusercontent.com/TonnamStudio/GoLauncher/main/installer/$setupName"
}
$jsonText = $manifest | ConvertTo-Json -Depth 4
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText("$SourceDir\version.json", $jsonText, $utf8NoBom)

# Keep version badges & direct download links in README.md synchronized automatically
$readmePath = "$SourceDir\README.md"
if (Test-Path $readmePath) {
    $readme = [System.IO.File]::ReadAllText($readmePath)
    $readme = $readme -replace "version-[0-9]+\.[0-9]+\.[0-9]+-10b981", "version-$ver-10b981"
    $readme = $readme -replace "GoLauncher_[0-9]+\.[0-9]+\.[0-9]+_x64-setup\.exe", $setupName
    $readme = $readme -replace "Download GoLauncher [0-9]+\.[0-9]+\.[0-9]+ Setup", "Download GoLauncher $ver Setup"
    [System.IO.File]::WriteAllText($readmePath, $readme, $utf8NoBom)
}

# Remove accidental raw Cargo target files in Github\GoLauncher while preserving .git, LICENSE, .gitattributes
Get-ChildItem -Force $GithubDir | Where-Object {
    $_.Name -notin @(".git", "LICENSE", ".gitattributes")
} | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue

# Sync clean project files (excluding heavy build caches)
robocopy $SourceDir $GithubDir /E /XD node_modules dist target .git release-installer gen /XF *.log .env.google /NFL /NDL /NJH /NJS | Out-Null

# Copy latest NSIS Setup .exe into Github\GoLauncher\installer\ so GitHub Desktop direct push works out of the box
if (Test-Path $setupSrc) {
    New-Item -ItemType Directory -Force -Path "$GithubDir\installer" | Out-Null
    Copy-Item $setupSrc "$GithubDir\installer\$setupName" -Force
}

Write-Host "Synced GoLauncher v$ver + installer/$setupName to $GithubDir"
