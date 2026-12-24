# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# PhET'in 3B simülasyonlarını Windows'ta tek tek açar, ilk ekranına girer, fareyle sürükler ve kapatır.
# Bellek, işlemci, kapanış ve ekran görüntüsü günlüğe yazılır
param([string]$Exe)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Win {
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
}
'@
$env:KIZIL_GUNLUK = '1'
$b = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
function Shot($name) {
  $i = New-Object Drawing.Bitmap $b.Width, $b.Height
  [Drawing.Graphics]::FromImage($i).CopyFromScreen(0, 0, 0, 0, $i.Size)
  $m = New-Object IO.MemoryStream
  $i.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg)
  "RESIM $name $([Convert]::ToBase64String($m.ToArray()))"
}
# Sayfa alanının oranı olarak verilen noktalar; üstte sekmeler ve adres çubuğu var
$top = 90
function Move-To($x, $y) { [Win]::SetCursorPos([int]($b.Width * $x), [int]($top + ($b.Height - $top) * $y)) | Out-Null; Start-Sleep -Milliseconds 40 }
function Drag($x, $y, $dx) {
  Move-To $x $y; [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
  1..12 | ForEach-Object { Move-To ($x + $dx * $_ / 12) $y }
  [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
}
$bad = 0
foreach ($s in 'molecule-shapes', 'molecule-shapes-basics', 'build-a-molecule', 'density', 'buoyancy', 'buoyancy-basics') {
  $p = Start-Process -FilePath $Exe -PassThru -RedirectStandardError "$s.txt" -ArgumentList "https://phet.colorado.edu/sims/html/$s/latest/${s}_all.html?locale=tr"
  $null = $p.Handle
  Start-Sleep 5; $p.Refresh()
  [Win]::ShowWindow($p.MainWindowHandle, 3) | Out-Null; [Win]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
  Start-Sleep 17
  Drag 0.3 0.48 0
  Start-Sleep 6
  Drag 0.45 0.5 0.12
  Start-Sleep 5; $p.Refresh()
  $c = $p.TotalProcessorTime.TotalSeconds; Start-Sleep 4; $p.Refresh()
  $web = @(Get-Process msedgewebview2 -ErrorAction SilentlyContinue).Count
  $line = "### ${s}: '$($p.MainWindowTitle)', bellek $([int]($p.WorkingSet64 / 1MB)) MB (özel $([int]($p.PrivateMemorySize64 / 1MB))), işlemci $([math]::Round(($p.TotalProcessorTime.TotalSeconds - $c) / 4, 2)) çekirdek, WebView2 süreci $web"
  Shot $s
  $alive = -not $p.HasExited
  if ($alive) { $p.CloseMainWindow() | Out-Null }
  $quit = $p.WaitForExit(8000)
  if (-not $quit) { $p.Kill() }
  "$line, kapanış $(if (-not $alive) { 'KENDİ KAPANDI' } elseif (-not $quit) { 'ASILI' } else { $p.ExitCode })"
  if (-not $alive -or -not $quit -or $p.ExitCode -ne 0 -or $web) { $bad++ }
  Get-Content "$s.txt" -ErrorAction SilentlyContinue | Select-String 'WebGL|motor de|hata' | Select-Object -First 8
}
exit $bad
