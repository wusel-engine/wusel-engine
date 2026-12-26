# SPDX-License-Identifier: GPL-3.0-or-later
# test-online-setup.ps1 <online setup> <folder for pictures>: the small online setup on a real
# Windows, with a made-up release on this computer. Loads, checks, starts, takes away what it
# brought, and says what went wrong. For machines of the CI: it changes the look of Windows.
param([Parameter(Mandatory)][string]$Setup, [string]$Pictures = "pictures")
$ErrorActionPreference = "Stop"
$Setup = (Resolve-Path $Setup).Path
New-Item -ItemType Directory -Force $Pictures | Out-Null
$Pictures = (Resolve-Path $Pictures).Path
$work = "$env:RUNNER_TEMP\online"
New-Item -ItemType Directory -Force "$work\release" | Out-Null
$port = 47911
$look = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
$script:bad = 0
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
Add-Type -Namespace Win -Name User -MemberDefinition '[DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr w, uint m, IntPtr a, IntPtr b); [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();'
$null = [Win.User]::SetProcessDPIAware()
$shell = New-Object -ComObject WScript.Shell

function Check([string]$what, [bool]$is) {
  if ($is) { "ok      $what" } else { "WRONG   $what"; $script:bad++ }
}
function Until([scriptblock]$is, [double]$seconds = 20) {
  $w = [Diagnostics.Stopwatch]::StartNew()
  while (-not (& $is) -and $w.Elapsed.TotalSeconds -lt $seconds) { Start-Sleep -Milliseconds 100 }
  return [bool](& $is)
}
function Online([string]$how, [string]$language = "en") {
  $env:WUSEL_RELEASES = "http://127.0.0.1:$port/$how"
  $env:WUSEL_LANG = $language
  Remove-Item "$work\started.txt" -ErrorAction SilentlyContinue
  $p = Start-Process $Setup -PassThru
  $null = $p.Handle
  $null = Until { $p.Refresh(); $p.HasExited -or $p.MainWindowHandle -ne 0 } 10
  return $p
}
# all that can be read in its window
function Says([Diagnostics.Process]$p) {
  $p.Refresh()
  if ($p.HasExited -or $p.MainWindowHandle -eq 0) { return "" }
  try {
    $all = [Windows.Automation.AutomationElement]::FromHandle($p.MainWindowHandle).FindAll("Children", [Windows.Automation.Condition]::TrueCondition)
    return ($all | Where-Object { -not $_.Current.IsOffscreen } | ForEach-Object { $_.Current.Name }) -join " | "
  } catch { return "" }
}
function Picture([Diagnostics.Process]$p, [string]$name) {
  $null = $shell.AppActivate($p.Id)
  Start-Sleep -Milliseconds 400
  $r = [Windows.Automation.AutomationElement]::FromHandle($p.MainWindowHandle).Current.BoundingRectangle
  $i = New-Object System.Drawing.Bitmap ([int]$r.Width), ([int]$r.Height)
  [System.Drawing.Graphics]::FromImage($i).CopyFromScreen([int]$r.X, [int]$r.Y, 0, 0, $i.Size)
  $i.Save("$Pictures\$name.png")
}
function Press([Diagnostics.Process]$p, [string]$keys) {
  $null = $shell.AppActivate($p.Id)
  Start-Sleep -Milliseconds 300
  $shell.SendKeys($keys)
}
function Left() { @(Get-ChildItem $env:TEMP -Directory -Filter "wusel-engine-online-*").Count }

# a program in the place of the setup: it says that it was started, and stays for a moment
@'
fn main() {
    let me = std::env::current_exe().unwrap();
    std::fs::write(std::env::var("WUSEL_STARTED").unwrap(), me.to_str().unwrap()).unwrap();
    std::thread::sleep(std::time::Duration::from_secs(3));
}
'@ | Set-Content "$work\made_up.rs"
rustc -O "$work\made_up.rs" -o "$work\release\Wusel-Engine-Setup.exe"
$env:WUSEL_STARTED = "$work\started.txt"
# (as large as a small setup)
$f = [IO.File]::Open("$work\release\Wusel-Engine-Setup.exe", "Append"); $f.Write((New-Object byte[] 24MB), 0, 24MB); $f.Close()
$sum = (Get-FileHash "$work\release\Wusel-Engine-Setup.exe").Hash.ToLower()
[IO.File]::WriteAllText("$work\release\SHA256SUMS", "$sum  wusel-engine-0.9.42-setup.exe`n$sum  Wusel-Engine-Setup.exe`n")
$server = Start-Process python "$PSScriptRoot\made-up-release.py $port $work\release" -PassThru -NoNewWindow
$null = Until { try { (Invoke-WebRequest "http://127.0.0.1:$port/good/SHA256SUMS").StatusCode -eq 200 } catch { $false } }

"== what the file is"
$v = (Get-Item $Setup).VersionInfo
Check "its name and version ($($v.FileDescription) $($v.FileVersion))" ($v.FileDescription -eq "Wusel Engine Online Setup" -and $v.FileVersion -match "^\d+\.\d+\.\d+$")
"        $((Get-Item $Setup).Length) bytes"

"== loads and starts"
$w = [Diagnostics.Stopwatch]::StartNew()
$p = Online "good"
Check "the setup is started" (Until { Test-Path "$work\started.txt" })
"        after $([math]::Round($w.Elapsed.TotalSeconds, 1)) s"
$at = Get-Content "$work\started.txt"
Check "from its own folder ($at)" ($at -like "*\wusel-engine-online-$($p.Id)\Wusel-Engine-Setup.exe")
Check "its window is gone by then" (Until { $p.Refresh(); $p.HasExited -or $p.MainWindowHandle -eq 0 } 2)
Check "it ends with the setup" ($p.WaitForExit(15000) -and $p.ExitCode -eq 0)
Check "and leaves nothing" ((Left) -eq 0)

"== on its way"
foreach ($dark in 0, 1) {
  $null = New-Item -Force $look -ErrorAction SilentlyContinue
  Set-ItemProperty $look AppsUseLightTheme (1 - $dark) -Type DWord
  $p = Online "slow" $(if ($dark) { "de" } else { "en" })
  $part = if ($dark) { "Version 0\.9\.42: \d+ von 25 MB" } else { "Version 0\.9\.42: \d+ of 25 MB" }
  Check "says how far it is" (Until { (Says $p) -match $part })
  Start-Sleep 2
  "        $(Says $p)"
  Picture $p $(if ($dark) { "loading-dark" } else { "loading-light" })
  Press $p $(if ($dark) { "{ESC}" } else { "{ENTER}" })
  Check "stops when told to" ($p.WaitForExit(6000))
  if (-not $p.HasExited) { $p.Kill() }
  Check "starts nothing, leaves nothing" (-not (Test-Path "$work\started.txt") -and (Left) -eq 0)
}

"== something is wrong"
foreach ($case in @(@("wrong", "damaged on its way"), @("cut", "cannot be reached"), @("gone", "cannot be reached"))) {
  $p = Online $case[0]
  Check "$($case[0]): says so" (Until { (Says $p) -match $case[1] })
  "        $(Says $p)"
  Check "$($case[0]): offers to try again" ((Says $p) -match "Try again" -and (Says $p) -match "Download page" -and (Says $p) -match "Close")
  if ($case[0] -eq "wrong") {
    Picture $p "damaged-dark"
    Press $p "{ENTER}"
    Check "Enter tries again" (Until { (Says $p) -match "Fetching Wusel Engine" } 3)
    Check "and says so again" (Until { (Says $p) -match "damaged on its way" })
  }
  Press $p "{ESC}"
  Check "$($case[0]): Escape closes it" ($p.WaitForExit(6000))
  if (-not $p.HasExited) { $p.Kill() }
  Check "$($case[0]): starts nothing, leaves nothing" (-not (Test-Path "$work\started.txt") -and (Left) -eq 0)
}

"== without a net, in all languages"
$server.Kill()
Set-ItemProperty $look AppsUseLightTheme 1 -Type DWord
foreach ($l in "en", "de", "fr", "es", "ru", "zh", "pl") {
  $w = [Diagnostics.Stopwatch]::StartNew()
  $p = Online "good" $l
  # (three buttons: something went wrong)
  Check "$l says so" (Until { ((Says $p) -split " \| ").Count -ge 5 -and (Says $p) -notmatch "…" } 30)
  "        after $([math]::Round($w.Elapsed.TotalSeconds, 1)) s: $(Says $p)"
  Picture $p "no-net-$l"
  $null = [Win.User]::PostMessageW($p.MainWindowHandle, 0x10, 0, 0)
  Check "$l closes" ($p.WaitForExit(6000))
  if (-not $p.HasExited) { $p.Kill() }
}
if ($script:bad) { "$script:bad wrong"; exit 1 }
"all is well"
