# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Yayındaki eski bir sürümü açar, yeni sürüme kendisinin geçip geçmediğine bakar
# Own: "Yeniden başlat"a basılınca açılacak program; yayınlanmamış sürümün açılışını denemek için
# Start: yayındaki eski sürüm yerine açılacak program; yeni güncelleyicinin kendisini denemek için
param([string]$From, [string]$To, [string]$Own, [string]$Start)
$ErrorActionPreference = 'Continue'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class W {
  public struct P { public int X, Y; } public struct Q { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref P p);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out Q r);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
}
'@
$env:KIZIL_GUNLUK = '1'
function Shot($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $i = New-Object Drawing.Bitmap $b.Width, $b.Height
  [Drawing.Graphics]::FromImage($i).CopyFromScreen(0, 0, 0, 0, $i.Size)
  $s = New-Object Drawing.Bitmap $i, 960, ([int](960 * $b.Height / $b.Width))
  $m = New-Object IO.MemoryStream
  $s.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg)
  "RESIM $name $([Convert]::ToBase64String($m.ToArray()))"
}
# Üstteki kartın kırmızı düğmesi (src/ui.rs, draw_card)
function Press($p) {
  $p.Refresh(); $h = $p.MainWindowHandle
  [W]::SetForegroundWindow($h) | Out-Null
  $q = New-Object W+Q; [W]::GetClientRect($h, [ref]$q) | Out-Null
  $w = [math]::Min($q.R - 24, 460)
  $c = New-Object W+P; $c.X = [int](($q.R - $w) / 2 + $w - 187); $c.Y = [int]($env:UST) + 10 + 83
  [W]::ClientToScreen($h, [ref]$c) | Out-Null
  "### tıklanan yer $($c.X),$($c.Y), pencere $($q.R)x$($q.B)"
  [W]::SetCursorPos($c.X, $c.Y) | Out-Null; Start-Sleep -Milliseconds 400
  [W]::mouse_event(2, 0, 0, 0, 0); Start-Sleep -Milliseconds 80; [W]::mouse_event(4, 0, 0, 0, 0)
}
function Sum($f) { (Get-FileHash $f -Algorithm SHA256).Hash.ToLower() }
function Ver($f) { (& $f --surum | Out-String).Trim() }
$d = New-Item -ItemType Directory "$env:RUNNER_TEMP\kizil-gecis-$(Get-Random)"
$env:KIZIL_DATA = "$d-veri"
$exe = "$d\Kizil.exe"
if ($Start) { Copy-Item $Start $exe } else { Invoke-WebRequest "https://github.com/Ozispro/kizil/releases/download/v$From/Kizil-V.$From-Windows.exe" -OutFile $exe }
Invoke-WebRequest "https://github.com/Ozispro/kizil/releases/download/v$To/Kizil-V.$To-Windows.exe" -OutFile "$env:RUNNER_TEMP\yeni.exe"
$old = Sum $exe; $want = Sum "$env:RUNNER_TEMP\yeni.exe"
"### başlangıç: $From $old"
$p = Start-Process $exe -PassThru -RedirectStandardError ilk.txt
if ($From -eq '0.4.4') { Start-Sleep 25; Shot 'soru'; Press $p }
$t = Get-Date; $ok = $false
if ($Start) { 1..12 | ForEach-Object { Start-Sleep -Milliseconds 350; Shot "inis$_" } }
while (((Get-Date) - $t).TotalSeconds -lt 240) { Start-Sleep 2; if ((Test-Path $exe) -and -not (Test-Path "$exe.yeni") -and (Sum $exe) -eq $want) { $ok = $true; break } }
"### dosya yeni sürümle birebir aynı: $ok, $([int]((Get-Date) - $t).TotalSeconds) saniyede"
Start-Sleep 4; $p.Refresh()
"### güncelleme sırasında açık kaldı: $(-not $p.HasExited)"
Get-ChildItem $d | ForEach-Object { "###   $($_.Name) $($_.Length)" }
Shot 'hazir'; if ($Own) { Copy-Item $Own $exe -Force }
Press $p; Start-Sleep 5; Shot 'animasyon'; Start-Sleep 14
$n = @(Get-Process Kizil -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0)
"### yeniden başlatınca: eski süreç kapandı $($p.HasExited), pencereli süreç $($n.Count), başlık '$($n[0].MainWindowTitle)'"
$front = $n.Count -ge 1 -and [W]::GetForegroundWindow() -eq $n[0].MainWindowHandle
"### yeni pencere önde: $front"
Shot 'yeni'
"### sürüm: $(Ver $exe)"
Get-ChildItem $d | ForEach-Object { "###   $($_.Name) $($_.Length)" }
Get-Content ilk.txt -ErrorAction SilentlyContinue | Select-Object -First 25
Get-ChildItem $env:LOCALAPPDATA, $env:APPDATA -Directory -Filter 'Kizil*' | ForEach-Object { Get-ChildItem $_.FullName -Recurse -File -Include '*.log', '*unluk*', 'hata*' | ForEach-Object { "--- $($_.FullName)"; Get-Content $_.FullName -Tail 20 } }
$fine = ($front -or -not $Own) -and $ok -and $p.HasExited -and $n.Count -ge 1 -and (Ver $exe) -eq $To -and -not (Test-Path "$exe.eski")
"### SONUÇ: $fine"
Get-Process Kizil -ErrorAction SilentlyContinue | Stop-Process -Force
if (-not $fine) { exit 1 }
