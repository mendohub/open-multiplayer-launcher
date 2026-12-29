# Makes the .msi from the release build of the launcher. Use build_installer.bat.
param([Parameter(Mandatory)] [string] $Launcher)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Launcher = (Resolve-Path $Launcher).Path
Set-Location $PSScriptRoot

# WiX Toolset 3.14.1, from its official releases. It is only downloaded once.
$wixUrl = 'https://github.com/wixtoolset/wix3/releases/download/wix3141rtm/wix314-binaries.zip'
$wixHash = '6AC824E1642D6F7277D0ED7EA09411A508F6116BA6FAE0AA5F2C7DAA2FF43D31'
$wix = Join-Path $PSScriptRoot '.wix'

# Languages of the installer, by the ones of Windows that show each of them.
# Any other one gets it in English.
$languages = [ordered]@{
    'es-es' = 3082, 1034, 2058, 4106, 5130, 6154, 7178, 8202, 9226, 10250, 11274, 12298, 13322,
        14346, 15370, 16394, 17418, 18442, 19466, 20490, 21514, 22538
    'pt-br' = 1046, 2070
}

function Invoke-Tool([string] $name, [string[]] $arguments) {
    & (Join-Path $wix $name) -nologo @arguments
    if ($LASTEXITCODE -ne 0) { throw "$name failed with code $LASTEXITCODE" }
}

# The objects of Windows Installer do not tell PowerShell what they have.
function Invoke-Com($object, [string] $member, [string] $kind, [object[]] $arguments) {
    $object.GetType().InvokeMember($member, $kind, $null, $object, $arguments)
}

# Like the WiSubStg.vbs and WiLangId.vbs samples of Microsoft.
function Add-Languages([string] $msi) {
    $installer = New-Object -ComObject WindowsInstaller.Installer
    $database = Invoke-Com $installer 'OpenDatabase' 'InvokeMethod' @($msi, 1)
    $view = Invoke-Com $database 'OpenView' 'InvokeMethod' @('SELECT `Name`, `Data` FROM _Storages')
    $ids = @()
    foreach ($language in $languages.Keys) {
        foreach ($id in $languages[$language]) {
            $record = Invoke-Com $installer 'CreateRecord' 'InvokeMethod' @(2)
            Invoke-Com $record 'StringData' 'SetProperty' @(1, "$id")
            Invoke-Com $view 'Execute' 'InvokeMethod' @($record)
            Invoke-Com $record 'SetStream' 'InvokeMethod' @(2, "$work\$language.mst")
            Invoke-Com $view 'Modify' 'InvokeMethod' @(3, $record)
            $ids += $id
        }
    }
    $summary = Invoke-Com $database 'SummaryInformation' 'GetProperty' @(1)
    Invoke-Com $summary 'Property' 'SetProperty' @(7, "Intel;1033,$($ids -join ',')")
    Invoke-Com $summary 'Persist' 'InvokeMethod' @()
    Invoke-Com $database 'Commit' 'InvokeMethod' @()

    $view = Invoke-Com $database 'OpenView' 'InvokeMethod' @('SELECT `Name` FROM _Storages')
    Invoke-Com $view 'Execute' 'InvokeMethod' @()
    $stored = 0
    while (Invoke-Com $view 'Fetch' 'InvokeMethod' @()) { $stored++ }
    if ($stored -ne $ids.Count) { throw "Only $stored of $($ids.Count) languages were stored" }

    # The file stays open until they are gone.
    $record = $summary = $view = $database = $installer = $null
    [GC]::Collect()
    [GC]::WaitForPendingFinalizers()
}

if (-not (Test-Path (Join-Path $wix 'light.exe'))) {
    Write-Host 'Downloading WiX Toolset 3.14.1...'
    $zip = Join-Path ([IO.Path]::GetTempPath()) "wix314-$PID.zip"
    try {
        [Net.ServicePointManager]::SecurityProtocol = 'Tls12'
        Invoke-WebRequest $wixUrl -OutFile $zip -UseBasicParsing
        if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $wixHash) {
            throw 'The download of WiX failed its check'
        }
        Expand-Archive $zip $wix -Force
    } finally {
        Remove-Item $zip -ErrorAction SilentlyContinue
    }
}

$info = (Get-Item $Launcher).VersionInfo
$version = '{0}.{1}.{2}' -f $info.FileMajorPart, $info.FileMinorPart, $info.FileBuildPart
$work = Join-Path $PSScriptRoot '..\native\target\installer'
# Nothing of a previous build can end up in this one.
$null = New-Item $work -ItemType Directory -Force
Remove-Item "$work\*" -Recurse -Force

Invoke-Tool 'candle.exe' @(
    "-dLauncher=$Launcher", "-dVersion=$version", "-dProductCode=$([guid]::NewGuid())"
    '-arch', 'x86', '-out', "$work\launcher.wixobj", 'launcher.wxs'
)
foreach ($language in @('en-us') + $languages.Keys) {
    # On purpose: it goes to a folder of the user (ICE91), and replaces the same
    # version (ICE61). Only the texts change, so checking one of them is enough.
    $checks = @(if ($language -eq 'en-us') { '-sice:ICE91', '-sice:ICE61' } else { '-sval' })
    Invoke-Tool 'light.exe' ($checks + @(
        '-ext', 'WixUIExtension', '-ext', 'WixUtilExtension', "-cultures:$language", '-loc', "lang\$language.wxl"
        '-spdb', '-out', "$work\$language.msi", "$work\launcher.wixobj"
    ))
}

# A single file with every language: Windows applies the one of the user.
$base = "$work\en-us.msi"
foreach ($language in $languages.Keys) {
    Invoke-Tool 'torch.exe' @('-t', 'language', $base, "$work\$language.msi", '-out', "$work\$language.mst")
}
Add-Languages $base

$dist = Join-Path $PSScriptRoot '..\dist'
$null = New-Item $dist -ItemType Directory -Force
$msi = "omp-launcher-$version.msi"
Copy-Item $base (Join-Path $dist $msi) -Force
Write-Host "Installer: dist\$msi"
