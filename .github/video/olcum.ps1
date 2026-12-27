# Geçici: 0.5.0 videosundaki çizelgeler için açılış süresi ve bellek. Bütün tarayıcılar aynı yolla ölçülür
param([string]$Exe, [string]$Eski)
Add-Type @"
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices;
public static class P {
  delegate bool F(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(F f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int s);
  struct R { public int a, b, c, d; }
  static HashSet<IntPtr> All() { var s = new HashSet<IntPtr>(); EnumWindows((h, l) => { R r; int c = 0; if (IsWindowVisible(h) && GetWindowRect(h, out r) && r.c - r.a > 400 && r.d - r.b > 300) { DwmGetWindowAttribute(h, 14, out c, 4); if (c == 0) s.Add(h); } return true; }, IntPtr.Zero); return s; }
  public static double Open(string exe, string args, int max) {
    var old = All(); var w = Stopwatch.StartNew(); Process.Start(new ProcessStartInfo(exe, args) { UseShellExecute = false });
    while (w.ElapsedMilliseconds < max) { foreach (var h in All()) if (!old.Contains(h)) { uint p; GetWindowThreadProcessId(h, out p); return w.Elapsed.TotalMilliseconds; } System.Threading.Thread.Sleep(1); }
    return -1; }
}
"@
$t = "$env:TEMP\olc"; New-Item -ItemType Directory -Force $t | Out-Null
$sayfa = 'https://tr.wikipedia.org/wiki/T%C3%BCrkiye'
$L = [ordered]@{
  'Kizil 0.5.0' = @{ e = $Exe; n = @((Get-Item $Exe).BaseName, 'msedgewebview2'); a = '' }
  'Kizil 0.4.7' = @{ e = $Eski; n = @((Get-Item $Eski).BaseName, 'msedgewebview2'); a = '' }
  'Chrome' = @{ e = 'C:\Program Files\Google\Chrome\Application\chrome.exe'; n = @('chrome'); a = "--user-data-dir=$t\c --no-first-run --no-default-browser-check" }
  'Edge' = @{ e = 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'; n = @('msedge'); a = "--user-data-dir=$t\e --no-first-run --no-default-browser-check" }
  'Firefox' = @{ e = 'C:\Program Files\Mozilla Firefox\firefox.exe'; n = @('firefox'); a = "-no-remote -profile $t\f" }
}
New-Item -ItemType Directory -Force "$t\f" | Out-Null
function Bitir($b) { Get-Process $b.n -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0 | ForEach-Object { $_.CloseMainWindow() | Out-Null }; Start-Sleep 2; Get-Process $b.n -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 2 }
function Orta($x) { $s = @($x | Sort-Object); $s[[int][math]::Floor($s.Count / 2)] }
function Bellek($b) { $r = '^(' + (($b.n | ForEach-Object { [regex]::Escape($_) }) -join '|') + ')(#\d+)?$'; $q = Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $_.Name -match $r }; [pscustomobject]@{ mb = [math]::Round(($q | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB); ad = (($q | Group-Object { $_.Name -replace '#.*' } | ForEach-Object { "$($_.Name)x$($_.Count)" }) -join ' ') } }
Get-Process msedge, msedgewebview2, chrome, firefox -ErrorAction SilentlyContinue | Stop-Process -Force
$out = @()
foreach ($k in $L.Keys) { [P]::Open($L[$k].e, $L[$k].a, 30000) | Out-Null; Start-Sleep 10; Bitir $L[$k] }  # ilk açılış sayılmaz
$ac = @{}; $be = @{}; foreach ($k in $L.Keys) { $ac[$k] = @(); $be[$k] = @() }
foreach ($i in 1..7) { foreach ($k in $L.Keys) { $ac[$k] += [math]::Round([P]::Open($L[$k].e, $L[$k].a, 30000)); Start-Sleep 3; Bitir $L[$k] } }
foreach ($i in 1..3) { foreach ($k in $L.Keys) { [P]::Open($L[$k].e, "$($L[$k].a) $sayfa", 30000) | Out-Null; Start-Sleep 25; $m = Bellek $L[$k]; $be[$k] += $m.mb; "${k}: $($m.mb) MB $($m.ad)"
  if ($i -eq 1) { $w = (Get-Process $L[$k].n -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | Select-Object -First 1).MainWindowTitle; "::notice::PENCERE ${k}: $w | $($m.ad)" }
  Bitir $L[$k] } }
foreach ($k in $L.Keys) { "::notice::SONUC ${k}: acilis $(Orta $ac[$k]) ms [$($ac[$k] -join ' ')] bellek $(Orta $be[$k]) MB [$($be[$k] -join ' ')]" }
"::notice::MAKINE $((Get-CimInstance Win32_Processor).Name) $([Environment]::ProcessorCount) cekirdek, $((Get-CimInstance Win32_OperatingSystem).Caption)"
