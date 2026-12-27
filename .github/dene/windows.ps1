# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Yayındaki gibi derlenen programı Windows'ta gerçekten açar: pencere, bellek, gerçek bir PhET simülasyonu.
# Ekran görüntüleri günlükten okunabilsin diye base64 basılır
param([string]$Exe)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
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
$bad = 0
function Try-Page($name, $sec, $url) {
  $a = @{ FilePath = $Exe; PassThru = $true; RedirectStandardError = "$name.txt" }
  if ($url) { $a.ArgumentList = $url }
  $p = Start-Process @a
  Start-Sleep $sec
  $p.Refresh()
  $web = @(Get-Process msedgewebview2 -ErrorAction SilentlyContinue).Count
  $all = Get-Process $p.ProcessName -ErrorAction SilentlyContinue | Measure-Object PrivateMemorySize64 -Sum
  "### ${name}: $($all.Count) Kızıl süreci, toplam $([int]($all.Sum / 1MB)) MB"
  "### ${name}: açık $(-not $p.HasExited), pencere '$($p.MainWindowTitle)', bellek $([int]($p.WorkingSet64 / 1MB)) MB, WebView2 süreci $web"
  if ($p.HasExited -or $p.MainWindowTitle -notmatch 'Kizil') { $script:bad++ }
  Shot $name
  if (-not $p.HasExited) { $p.CloseMainWindow() | Out-Null; Start-Sleep 3; if (-not $p.HasExited) { $p.Kill() } }
  Get-Content "$name.txt" -ErrorAction SilentlyContinue | Select-Object -First 16
  Get-Content "$name.txt" -ErrorAction SilentlyContinue | Select-String 'WebGL|motor de|boş yer'
}
"### boyut: $([math]::Round((Get-Item $Exe).Length / 1MB, 1)) MB"
Try-Page 'ilk' 12 ''
Try-Page 'phet' 30 'https://phet.colorado.edu/sims/html/forces-and-motion-basics/latest/forces-and-motion-basics_all.html?locale=tr'
Try-Page 'phet3b' 30 'https://phet.colorado.edu/sims/html/density/latest/density_all.html?locale=tr'
Try-Page 'kutu' 18 'https://www.bbc.com/turkce'
Try-Page 'youtube' 25 'https://www.youtube.com/'
exit $bad
