# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# İki programın penceresi ne kadar sürede çiziliyor? Sırayla açılır, her seferinde boş veri klasörüyle
param([string]$A, [string]$B)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Shot($name) {
  $s = New-Object Drawing.Bitmap 700, 420
  [Drawing.Graphics]::FromImage($s).CopyFromScreen(0, 0, 0, 0, $s.Size)
  $m = New-Object IO.MemoryStream; $s.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg)
  "RESIM $name $([Convert]::ToBase64String($m.ToArray()))"
}
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class V {
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Ri, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
}
'@
$px = New-Object Drawing.Bitmap 1, 90; $g = [Drawing.Graphics]::FromImage($px)
foreach ($n in 1..6) { foreach ($k in 'A', 'B') {
  $d = "$env:RUNNER_TEMP\ac-$k-$n"; New-Item -ItemType Directory $d | Out-Null
  $env:KIZIL_DATA = "$d\veri"; New-Item -ItemType Directory $env:KIZIL_DATA | Out-Null
  [IO.File]::WriteAllText("$env:KIZIL_DATA\kizil.json", '{"seen":"Kizil V.0.4.7","tabs":[]}')
  Copy-Item $(if ($k -eq 'A') { $A } else { $B }) "$d\Kizil.exe"
  $w = [Diagnostics.Stopwatch]::StartNew(); $p = Start-Process "$d\Kizil.exe" -PassThru; $win = 0; $draw = 0
  while ($w.ElapsedMilliseconds -lt 15000) {
    $p.Refresh()
    if (-not $win -and $p.MainWindowHandle -ne 0) { $win = $w.ElapsedMilliseconds; [V]::SetWindowPos($p.MainWindowHandle, [IntPtr](-1), 0, 0, 0, 0, 3) | Out-Null }
    # Pencerenin sol kenarından bir şerit: araç çubuğu (PANEL) görününce çizilmiş demektir
    if ($win) {
      $r = New-Object V+R; [V]::GetWindowRect($p.MainWindowHandle, [ref]$r) | Out-Null
      $g.CopyFromScreen($r.L + 20, $r.T + 40, 0, 0, $px.Size)
      $c = @(0..89 | Where-Object { $q = $px.GetPixel(0, $_); $q.R -eq 23 -and $q.G -eq 23 -and $q.B -eq 31 }).Count
      if ($c -ge 8) { $draw = $w.ElapsedMilliseconds; break }
    }
    Start-Sleep -Milliseconds 15
  }
  "### $k$n pencere $win ms, ilk çizim $draw ms, çubuk $c"
  if ($n -eq 1 -or -not $draw) { Shot "$k${n}a"; Start-Sleep -Milliseconds 700; Shot "$k${n}b"; Start-Sleep 2; Shot "$k${n}c" }
  Stop-Process $p -Force; Start-Sleep 1
} }
