param([string]$Exe, [string]$Maintenance)
$ErrorActionPreference='Stop'
if (!$Exe) {
    $package = Get-Content (Join-Path $PSScriptRoot '../dist/checksum.json') -Raw | ConvertFrom-Json
    $Exe = Join-Path $PSScriptRoot "../dist/$($package.name | Where-Object { $_ -like '*.exe' })"
}
if (Get-Process -Name 'RustClient','rustbuddy','rustbuddy-v*-windows-amd64' -ErrorAction SilentlyContinue) {
    throw 'Close Rust and RustBuddy before running the tray test.'
}
$exePath = (Resolve-Path $Exe).Path
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class RustBuddyTest {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string title);
 [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
 public static IntPtr Settings(uint expected) {
   IntPtr w=IntPtr.Zero;
   while((w=FindWindowEx(IntPtr.Zero,w,null,"RustBuddy"))!=IntPtr.Zero){
     uint pid; GetWindowThreadProcessId(w,out pid);
     if(pid==expected && IsWindowVisible(w)) return w;
   }
   return IntPtr.Zero;
 }
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr handle,out uint pid);
 [DllImport("user32.dll")] static extern bool PostMessage(IntPtr handle, uint msg, IntPtr wp, IntPtr lp);
 public static IntPtr Tray(uint expected) {
  IntPtr w=FindWindow("RustBuddy.Tray.1","RustBuddy");
  uint pid;
  GetWindowThreadProcessId(w,out pid);
  return pid==expected ? w : IntPtr.Zero;
 }
 public static void Close(IntPtr handle,uint expected) {
  uint pid;
  GetWindowThreadProcessId(handle,out pid);
  if(pid!=expected || !PostMessage(handle,16,IntPtr.Zero,IntPtr.Zero)) throw new Exception("Close failed");
 }
}
'@
$originalData = $env:LOCALAPPDATA
function Wait-RustBuddy([scriptblock]$Test,[string]$Step){
    foreach ($attempt in 1..100) {
        Start-Sleep -Milliseconds 80
        $program.Refresh()
        if ($program.HasExited) { throw "Early exit at $Step" }
        if (& $Test) { Write-Output "Pass $Step";return }
    }
    throw "Timeout $Step"
}
try {
    $env:LOCALAPPDATA = Join-Path ([System.IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
    # Keep the test offline even when the binary has a default update source.
    $profileDir = New-Item -ItemType Directory -Path (Join-Path $env:LOCALAPPDATA 'RustBuddy') -Force
    [System.IO.File]::WriteAllText((Join-Path $profileDir.FullName 'last-check'), [DateTimeOffset]::UtcNow.ToUnixTimeSeconds().ToString())
    foreach ($first in $true,$false) {
        $program=Start-Process -FilePath $exePath -PassThru -WindowStyle Hidden
        try {
            Wait-RustBuddy { [RustBuddyTest]::Tray($program.Id) -ne 0 } 'tray'
            if ($first) {
                Wait-RustBuddy { [RustBuddyTest]::Settings($program.Id) -ne 0 } 'first launch settings'
                Start-Sleep -Milliseconds 850
                $program.Refresh()
                [RustBuddyTest]::Close([RustBuddyTest]::Settings($program.Id),$program.Id)
                Wait-RustBuddy { [RustBuddyTest]::Settings($program.Id) -eq 0 } 'settings hidden'
                if (!(Test-Path (Join-Path $env:LOCALAPPDATA 'RustBuddy\config.toml'))) { throw 'Test settings missing' }
            } else {
                Start-Sleep -Milliseconds 550
                $program.Refresh()
                if ([RustBuddyTest]::Settings($program.Id) -ne 0) { throw 'Visible on second launch' }
                Write-Output 'Pass silent background start'
            }
            $second=Start-Process -FilePath $exePath -PassThru -WindowStyle Hidden
            if (!$second.WaitForExit(5000) -or $second.ExitCode -ne 0) { throw 'Duplicate app' }
            Wait-RustBuddy { [RustBuddyTest]::Settings($program.Id) -ne 0 } 'reuse original window'
            Start-Sleep -Milliseconds 400
            if (!$first) {
                [RustBuddyTest]::Close([RustBuddyTest]::Settings($program.Id),$program.Id)
                Wait-RustBuddy { [RustBuddyTest]::Settings($program.Id) -eq 0 } 'settings hidden before exit'
                Start-Sleep -Milliseconds 400
            }
        } finally {
            $tray=[RustBuddyTest]::Tray($program.Id)
            if ($tray -ne 0) {
                if ($Maintenance) {
                    $helper = Start-Process -FilePath $Maintenance -ArgumentList "close `"$exePath`"" -WindowStyle Hidden -PassThru -Wait
                    if ($helper.ExitCode -ne 0) { throw 'MSI helper could not close the app' }
                } else {
                    [RustBuddyTest]::Close($tray,$program.Id)
                }
                if (!$program.WaitForExit(5000) -or $program.ExitCode -ne 0) { throw "Exit failed $($program.HasExited) $($program.ExitCode)" }
                Write-Output 'Pass clean exit'
            }
        }
    }
} finally {
    $env:LOCALAPPDATA = $originalData
}
