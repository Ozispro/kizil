# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Verilen siteleri gerçek pencerede açar, tekerlekle aşağı yukarı gezer; sekme duruyor mu, neden:
#   site.ps1 kizil.exe "a.com b.com/x"
# Çıktıda sitenin yazıları yoktur: ekran görüntüsü, bellek ve kendi günlüklerimiz
param([string]$Exe, [string]$Sites)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type 'using System; using System.Runtime.InteropServices; public class Fare { [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, int d, UIntPtr e); }'
$env:KIZIL_GUNLUK = '1'
$log = "$env:LOCALAPPDATA\Kizil-Motor\hata.txt"
function Shot($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $i = New-Object Drawing.Bitmap $b.Width, $b.Height
  [Drawing.Graphics]::FromImage($i).CopyFromScreen(0, 0, 0, 0, $i.Size)
  $m = New-Object IO.MemoryStream
  (New-Object Drawing.Bitmap $i, 800, ([int](800 * $b.Height / $b.Width))).Save($m, [Drawing.Imaging.ImageFormat]::Jpeg)
  "RESIM $name $([Convert]::ToBase64String($m.ToArray()))"
}
$n = 0
foreach ($s in $Sites -split ' ') {
  $n++
  "### $s"
  Remove-Item $log -ErrorAction SilentlyContinue
  $p = Start-Process -FilePath $Exe -ArgumentList "https://$s" -PassThru -RedirectStandardError "s$n.txt"
  Start-Sleep 14
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  [System.Windows.Forms.Cursor]::Position = New-Object Drawing.Point ([int]($b.Width / 2)), ([int]($b.Height / 2))
  $was = 0
  foreach ($t in 1..60) {
    [Fare]::mouse_event(0x0800, 0, 0, $(if ($t % 30 -lt 20) { -360 } else { 480 }), [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 400
    if ($t % 10 -eq 0) {
      $l = @(Get-Process $p.ProcessName -ErrorAction SilentlyContinue | Sort-Object StartTime | ForEach-Object { "$($_.Id):$([int]($_.PrivateMemorySize64 / 1MB))" })
      "$t. adım, süreç:MB $($l -join ' ')"
    }
  }
  $p.Refresh()
  "açık $(-not $p.HasExited)"
  Shot "site$n"
  if (-not $p.HasExited) { $p.CloseMainWindow() | Out-Null; Start-Sleep 2; if (-not $p.HasExited) { $p.Kill() } }
  Get-Content $log -ErrorAction SilentlyContinue | Select-String -NotMatch 'winsock' | Select-Object -Last 12 | ForEach-Object { "hata.txt: $($_.Line.Substring(0, [Math]::Min(400, $_.Line.Length)))" }
  Get-Content "s$n.txt" -ErrorAction SilentlyContinue | Select-String 'panick|kutu|Fatal|memory|overflow|çöktü|Check failed' | Select-Object -Last 20 | ForEach-Object { $_.Line.Substring(0, [Math]::Min(300, $_.Line.Length)) }
}
