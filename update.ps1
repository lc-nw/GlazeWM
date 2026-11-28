<#
.SYNOPSIS
  Updates the GlazeWM dwm-master-stack fork from the latest GitHub release.

.DESCRIPTION
  Downloads the latest release asset, stops the running window manager,
  backs up the current binaries, installs the new ones, and restarts the
  window manager.

  Must be run on a machine that already has GlazeWM installed (official
  3.10.1 install is the expected base).

.PARAMETER InstallDir
  GlazeWM install directory.
  Default: C:\Program Files\glzr.io\GlazeWM

.PARAMETER Repo
  GitHub repository in "owner/name" form.
  Default: lc-nw/GlazeWM

.PARAMETER Force
  Reinstall even if the installed release tag matches the latest one.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File .\update.ps1
#>
param(
  [string]$InstallDir = 'C:\Program Files\glzr.io\GlazeWM',
  [string]$Repo = 'lc-nw/GlazeWM',
  [switch]$Force
)

$ErrorActionPreference = 'Stop'

# Relaunch with administrator rights, since Program Files needs elevation.
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = New-Object Security.Principal.WindowsPrincipal($identity)
$isAdmin = $principal.IsInRole(
  [Security.Principal.WindowsBuiltInRole]::Administrator
)

if (-not $isAdmin) {
  if (-not $PSCommandPath) {
    throw 'Save this script to a .ps1 file before running it.'
  }

  Write-Host 'Requesting administrator privileges...'

  $argList = @(
    '-NoProfile',
    '-ExecutionPolicy',
    'Bypass',
    '-File',
    ('"{0}"' -f $PSCommandPath)
  )

  if ($Force) {
    $argList += '-Force'
  }

  Start-Process -FilePath 'powershell.exe' -Verb RunAs -ArgumentList $argList
  exit
}

$exePath = Join-Path $InstallDir 'glazewm.exe'
$cliPath = Join-Path $InstallDir 'cli\glazewm.exe'
$versionFile = Join-Path $InstallDir '.fork-release'

if (-not (Test-Path $exePath)) {
  throw "GlazeWM not found at '$InstallDir'. Install the official release first, or pass -InstallDir."
}

[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$headers = @{ 'User-Agent' = 'glazewm-fork-updater' }

Write-Host "Checking the latest release of $Repo..."
$release = Invoke-RestMethod `
  -Uri "https://api.github.com/repos/$Repo/releases/latest" `
  -Headers $headers

$tag = $release.tag_name

$installedTag = $null
if (Test-Path $versionFile) {
  $installedTag = (Get-Content $versionFile -Raw).Trim()
}

if (-not $Force -and $installedTag -eq $tag) {
  Write-Host "Already up to date ($tag). Use -Force to reinstall."
  exit 0
}

$asset = $release.assets |
  Where-Object { $_.name -like '*.zip' } |
  Select-Object -First 1

if (-not $asset) {
  throw "No .zip asset found on release $tag."
}

$tempDir = Join-Path $env:TEMP ("glazewm-update-" + $tag)
Remove-Item -Recurse -Force $tempDir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Path $tempDir | Out-Null

$zipPath = Join-Path $tempDir 'release.zip'

Write-Host "Downloading $($asset.name)..."
Invoke-WebRequest `
  -Uri $asset.browser_download_url `
  -OutFile $zipPath `
  -Headers $headers `
  -UseBasicParsing

Write-Host 'Extracting...'
Expand-Archive -Path $zipPath -DestinationPath $tempDir -Force

$newExe = Join-Path $tempDir 'glazewm.exe'
$newCli = Join-Path $tempDir 'glazewm-cli.exe'

if (-not (Test-Path $newExe) -or -not (Test-Path $newCli)) {
  throw 'Unexpected asset contents (glazewm.exe or glazewm-cli.exe missing).'
}

# Stop the window manager gracefully so that windows are released.
if (Test-Path $cliPath) {
  Write-Host 'Stopping GlazeWM...'
  & $cliPath command wm-exit 2>$null | Out-Null
}

for ($i = 0; $i -lt 20; $i++) {
  $running = Get-Process glazewm -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -eq $exePath }

  if (-not $running) {
    break
  }

  Start-Sleep -Milliseconds 500
}

Get-Process glazewm, glazewm-watcher -ErrorAction SilentlyContinue |
  Where-Object { $_.Path -like "$InstallDir*" } |
  Stop-Process -Force -ErrorAction SilentlyContinue

Start-Sleep -Seconds 1

# Back up and replace the binaries.
Write-Host 'Backing up current binaries...'
Copy-Item $exePath ($exePath + '.bak') -Force

if (Test-Path $cliPath) {
  Copy-Item $cliPath ($cliPath + '.bak') -Force
} else {
  New-Item -ItemType Directory -Path (Split-Path $cliPath) | Out-Null
}

Write-Host 'Installing new binaries...'
Copy-Item $newExe $exePath -Force
Copy-Item $newCli $cliPath -Force
Set-Content -Path $versionFile -Value $tag

# Restart through Explorer so the WM keeps running at normal integrity.
Write-Host 'Starting GlazeWM...'
Start-Process -FilePath 'explorer.exe' -ArgumentList ('"{0}"' -f $exePath)
Start-Sleep -Seconds 3

$started = Get-Process glazewm -ErrorAction SilentlyContinue |
  Where-Object { $_.Path -eq $exePath }

if ($started) {
  Write-Host "Updated to $tag."
} else {
  Write-Warning 'Update installed, but GlazeWM did not start. Start it manually.'
}
