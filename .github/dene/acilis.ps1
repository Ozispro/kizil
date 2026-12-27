# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Pencere ne zaman çizilir (A yayındaki, B yeni), ilk açılışta tarama yazısı görünür mü? Görüntüler önce toplanır, sonra bakılır
param([string]$A, [string]$B)
Add-Type -AssemblyName System.Drawing
function Run($k, $n, $seen, $ms, $gap) {
  $d = "$env:RUNNER_TEMP\ac-$k-$n"; New-Item -ItemType Directory "$d\veri" | Out-Null
  $env:KIZIL_DATA = "$d\veri"
  if ($seen) { [IO.File]::WriteAllText("$d\veri\kizil.json", '{"seen":"Kizil V.0.4.7","tabs":[]}') }
  Copy-Item $(if ($k -eq 'A') { $A } else { $B }) "$d\Kizil.exe"
  $l = @(); $w = [Diagnostics.Stopwatch]::StartNew(); $p = Start-Process "$d\Kizil.exe" -PassThru
  while ($w.ElapsedMilliseconds -lt $ms) {
    $s = New-Object Drawing.Bitmap 700, 420; $t = $w.ElapsedMilliseconds
    [Drawing.Graphics]::FromImage($s).CopyFromScreen(0, 0, 0, 0, $s.Size); $l += , @($t, $s); Start-Sleep -Milliseconds $gap
  }
  Stop-Process $p -Force; Start-Sleep 1; , $l
}
foreach ($n in 1..5) { foreach ($k in 'A', 'B') {
  $draw = 0
  foreach ($x in (Run $k $n $true 2500 20)) {
    $c = 0; for ($i = 100; $i -lt 700; $i += 6) { for ($j = 0; $j -lt 420; $j += 6) { $q = $x[1].GetPixel($i, $j); if ($q.R -eq 23 -and $q.G -eq 23 -and $q.B -eq 31) { $c++ } } }
    if ($c -gt 60) { $draw = $x[0]; break }
  }
  "### $k$n çizildi: $draw ms"
} }
$i = 0
foreach ($x in (Run 'B' 'ilk' $false 8000 450)) {
  $m = New-Object IO.MemoryStream; $x[1].Save($m, [Drawing.Imaging.ImageFormat]::Jpeg); $i++
  "RESIM ilk$('{0:d2}' -f $i)t$($x[0]) $([Convert]::ToBase64String($m.ToArray()))"
}
