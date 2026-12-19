param([switch]$Install)
$ErrorActionPreference = 'Stop'
$dist = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../dist')).ProviderPath
$files = @(Get-Content -LiteralPath (Join-Path $dist 'checksum.json') -Raw | ConvertFrom-Json)
if ($files.Count -ne 2) { throw 'Expected exactly two checksums' }
foreach ($ext in 'exe','msi') {
    $record = @($files | Where-Object { $_.name -match "^rustbuddy-v\d+\.\d+\.\d+-windows-amd64\.$ext$" })
    if ($record.Count -ne 1) { throw "Invalid $ext entry" }
    $path = Join-Path $dist $record[0].name
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $record[0].sha256) { throw "Invalid checksum for $path" }
    if ($ext -eq 'msi') { $installer = $record[0] }
    Write-Output "Verified $path"
}
if (!$Install) { return }
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Installation test requires an isolated CI runner.' }
$app = Join-Path $env:LOCALAPPDATA 'Programs\RustBuddy\RustBuddy.exe'
if (Test-Path -LiteralPath $app) { throw 'RustBuddy already installed' }
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$settings = Join-Path $env:LOCALAPPDATA 'RustBuddy'
$startup = '"{0}" --tray' -f $app
function Test-RustBuddyStartup {
    if (!(Test-Path -LiteralPath $run)) { return $false }
    return (Get-Item -LiteralPath $run).GetValueNames() -contains 'RustBuddy'
}
if ((Test-Path $settings) -or (Test-RustBuddyStartup)) {
    throw 'Expected a clean RustBuddy profile'
}
function Invoke-RustBuddyInstaller([string]$Mode, [string]$Package, [string]$Options) {
    $file = Get-Item -LiteralPath $Package
    $log = Join-Path $env:RUNNER_TEMP "$($file.BaseName)-$($Mode.TrimStart('/')).log"
    Write-Host "MSI $Mode $($file.FullName) ($($file.Length) bytes)"
    $arguments = "$Mode `"$($file.FullName)`" /qn /norestart /L*v `"$log`" $Options"
    $p = Start-Process -FilePath 'msiexec.exe' -ArgumentList $arguments -WindowStyle Hidden -PassThru
    if (!$p.WaitForExit(120000)) { throw "MSI $Mode $Package timed out" }
    if ($p.ExitCode -ne 0) {
        if (Test-Path -LiteralPath $log) {
            Select-String -LiteralPath $log -Pattern 'Return value 3|Error [0-9]+|MainEngineThread|cannot open' -Context 3,1
        }
        throw "MSI $Mode $Package failed ($($p.ExitCode))"
    }
}
function Wait-RustBuddyTray {
    foreach ($attempt in 1..100) {
        Start-Sleep -Milliseconds 100
        $process = Get-Process -Name RustBuddy -ErrorAction SilentlyContinue
        if ($process -and $process.Path -eq $app -and [PackageTest]::FindWindow('RustBuddy.Tray.1','RustBuddy') -ne 0) {
            # Keep the process handle open so ExitCode survives the upgrade.
            $null = $process.Handle
            return $process
        }
    }
    throw 'Installed app did not start in the tray'
}
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class PackageTest {
    [DllImport("user32.dll",CharSet=CharSet.Unicode)]
    public static extern IntPtr FindWindow(string cls, string title);
}
'@
# Give the same payload an older MSI version to exercise a real major upgrade.
$previous = Join-Path $env:RUNNER_TEMP 'rustbuddy-previous.msi'
$upgrade = Join-Path $env:RUNNER_TEMP $installer.name
Copy-Item -LiteralPath (Join-Path $dist $installer.name) -Destination $upgrade
if ((Get-FileHash -LiteralPath $upgrade -Algorithm SHA256).Hash -ne $installer.sha256) {
    throw 'Staged upgrade differs from the release MSI'
}
$release = 'target/x86_64-pc-windows-msvc/release'
wix build resources/windows/RustBuddy.wxs -arch x64 -d Version=0.0.1 -d "AppFile=$release/rustbuddy.exe" -d "Maintenance=$release/maintenance.exe" -pdbtype none -out $previous
if ($LASTEXITCODE -ne 0) { throw 'Failed to build previous MSI' }
$installed = $previous
$hasTray = [bool](Get-Process -Name explorer -ErrorAction SilentlyContinue | Where-Object SessionId -eq (Get-Process -Id $PID).SessionId)
Invoke-RustBuddyInstaller '/i' $previous 'DESKTOPSHORTCUT=1'
try {
    if (!(Test-Path -LiteralPath $app)) { throw 'Missing executable' }
    $p = Start-Process -FilePath $app -ArgumentList '--smoke-test' -WindowStyle Hidden -Wait -PassThru
    if ($p.ExitCode -ne 0) { throw 'Installed EXE failed' }
    New-Item -ItemType Directory -Path $settings | Out-Null
    Set-Content (Join-Path $settings 'config.toml') "updates = false`ngamma = 165" -Encoding utf8NoBOM
    if (!(Test-Path $run)) { New-Item -Path $run -Force | Out-Null }
    New-ItemProperty -Path $run -Name RustBuddy -Value $startup -PropertyType String | Out-Null
    $options = ''
    if ($hasTray) {
        Start-Process -FilePath $app -WindowStyle Hidden
        $first = Wait-RustBuddyTray
        $options = 'RB_RESTART=1'
    } else {
        Write-Warning 'No Explorer shell. Testing MSI upgrade and removal without a running tray.'
    }
    Invoke-RustBuddyInstaller '/i' $upgrade $options
    $installed = $upgrade
    if ($hasTray) {
        if (!$first.WaitForExit(5000) -or $first.ExitCode -ne 0) { throw 'Upgrade failed to close the app' }
        $second = Wait-RustBuddyTray
    }
    if ((Get-ItemPropertyValue $run RustBuddy) -ne $startup) { throw 'Upgrade changed startup' }
    if ((Get-ItemPropertyValue 'HKCU:\Software\RustBuddy' Desktop) -ne 1) { throw 'Lost desktop shortcut' }
} finally {
    Invoke-RustBuddyInstaller '/x' $installed
}
if ($hasTray -and (!$second.WaitForExit(5000) -or $second.ExitCode -ne 0)) { throw 'Uninstall failed to close the app' }
if (Test-RustBuddyStartup) { throw 'Uninstall left startup enabled' }
if (!(Select-String -LiteralPath (Join-Path $settings 'config.toml') -Pattern '^gamma = 165$' -Quiet)) { throw 'Lost settings' }
if (Test-Path -LiteralPath $app) { throw 'Uninstall left the EXE behind' }
