# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Güncellemeden sonra yeniden başlayan pencere öne geliyor mu? Önde başka bir program varken açılır
param([string]$Exe)
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class F { [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); }
'@
$front = @{}
foreach ($again in 'false', 'true') {
  $d = New-Item -ItemType Directory "$env:RUNNER_TEMP\on-$again"
  $env:KIZIL_DATA = "$d"
  [IO.File]::WriteAllText("$d\kizil.json", "{`"resume`":$again,`"tabs`":[]}")
  $p = Start-Process $Exe -PassThru
  Start-Sleep 8; $p.Refresh()
  $front[$again] = $p.MainWindowHandle -ne 0 -and [F]::GetForegroundWindow() -eq $p.MainWindowHandle
  "### yeniden başlatma ${again}: pencere '$($p.MainWindowTitle)', önde $($front[$again])"
  Stop-Process $p -Force; Start-Sleep 2
}
if (-not $front['true']) { exit 1 }
