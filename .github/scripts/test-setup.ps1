# SPDX-License-Identifier: GPL-3.0-or-later
# test-setup.ps1 <setup.exe> [<folder for pictures>]: the setup on a real Windows, without anybody
# at it. Installs, starts, updates under a running program, removes, and looks at what is left.
# For machines of the CI: it takes away what it finds of the program.
param([Parameter(Mandatory)][string]$Setup, [string]$Pictures = "pictures")
$ErrorActionPreference = "Stop"
$Setup = (Resolve-Path $Setup).Path
New-Item -ItemType Directory -Force $Pictures | Out-Null
$Pictures = (Resolve-Path $Pictures).Path
$folder = "$env:LOCALAPPDATA\Programs\Wusel Engine"
$program = "$folder\wusel-engine.exe"
$data = "$env:APPDATA\wusel-engine"
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\WuselEngine"
$links = "$([Environment]::GetFolderPath('Programs'))\Wusel Engine.lnk", "$([Environment]::GetFolderPath('Desktop'))\Wusel Engine.lnk"
$script:bad = 0

function Check([string]$what, [bool]$is) {
  if ($is) { "ok      $what" } else { "WRONG   $what"; $script:bad++ }
}
# (a program with a window: nobody waits for it unless told to)
function Run([string]$file, [string]$line, [string]$pages = "") {
  if ($pages) { $env:WUSEL_PAGES = $pages }
  $p = Start-Process $file $line -PassThru -RedirectStandardError "$Pictures\last.txt" -RedirectStandardOutput "$Pictures\out.txt"
  $null = $p.Handle
  if (-not $p.WaitForExit(180000)) { "        it does not end: $file $line"; $p.Kill() }
  # (set to nothing it would still be there)
  Remove-Item Env:WUSEL_PAGES -ErrorAction SilentlyContinue
  Get-Content "$Pictures\out.txt", "$Pictures\last.txt" | Where-Object { $_ -match "error|warn|panick|installed|removed|Error" } | Select-Object -First 8 | ForEach-Object { "        $_" } | Out-Host
  return $p.ExitCode
}
function Until([scriptblock]$is, [int]$seconds = 30) {
  $w = [Diagnostics.Stopwatch]::StartNew()
  while (-not (& $is) -and $w.Elapsed.TotalSeconds -lt $seconds) { Start-Sleep -Milliseconds 200 }
  return [bool](& $is)
}
function Files([string]$of) {
  if (Test-Path $of) { Get-ChildItem -Recurse -File $of | ForEach-Object { $_.FullName.Substring($of.Length + 1) } }
}
function Screen([string]$name) {
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  [System.Drawing.Graphics]::FromImage($i).CopyFromScreen(0, 0, 0, 0, $i.Size)
  $i.Save("$Pictures\$name.png")
}
# (the first time Enter shows where one is, the second time it presses)
function Enter([Diagnostics.Process]$p) {
  foreach ($n in 1, 2) { $null = $shell.AppActivate($p.Id); Start-Sleep 1; $shell.SendKeys("{ENTER}") }
}
function Window([Diagnostics.Process]$p) { Until { $p.Refresh(); $p.HasExited -or $p.MainWindowHandle -ne 0 } 60 }

"== install"
$w = [Diagnostics.Stopwatch]::StartNew()
Check "installs ($([math]::Round((Get-Item $Setup).Length / 1MB)) MB)" ((Run $Setup "--silent") -eq 0)
"        in $([math]::Round($w.Elapsed.TotalSeconds, 1)) s"
Check "the files" ((Files $folder | Sort-Object) -join " " -eq "installed.json LICENSE LICENSE-fonts NOTICE.md README.txt wusel-engine.exe")
Files $folder | ForEach-Object { "        $_" }
Check "in the start menu, not on the desktop" ((Test-Path $links[0]) -and -not (Test-Path $links[1]))
$shell = New-Object -ComObject WScript.Shell
Check "that leads to the program" ($shell.CreateShortcut($links[0]).TargetPath -eq $program -and $shell.CreateShortcut($links[0]).WorkingDirectory -eq $folder)
Check "both where somebody wants that" ((Run $Setup "--silent --desktop") -eq 0 -and (Test-Path $links[0]) -and $shell.CreateShortcut($links[1]).TargetPath -eq $program)
Get-ItemProperty $key | Select-Object DisplayName, DisplayVersion, Publisher, DisplayIcon, InstallLocation, UninstallString, QuietUninstallString, EstimatedSize | Out-String
Check "an entry in the list of programs" ((Get-ItemProperty $key).InstallLocation -eq $folder)
$about = (Get-Item $program).VersionInfo
Check "a version in the file ($($about.ProductName) $($about.ProductVersion))" ($about.ProductName -eq "Wusel Engine" -and $about.ProductVersion -eq (Get-ItemProperty $key).DisplayVersion)
Check "no word of the web in it" ($null -eq (Get-Item $program -Stream Zone.Identifier -ErrorAction SilentlyContinue))
Check "nothing for the player yet" (-not (Test-Path $data))

"== an old file over a newer version"
function Installed([string]$version = "") {
  $file = "$folder\installed.json"
  $is = Get-Content -Raw $file | ConvertFrom-Json
  if ($version) { $is.version = $version; [IO.File]::WriteAllText($file, ($is | ConvertTo-Json)) }
  return $is.version
}
$this = Installed
$null = Installed "99.0.0"
Check "leaves it alone and says so" ((Run $Setup "--silent") -eq 0 -and (Get-Content -Raw "$Pictures\out.txt") -match "99\.0\.0 is there already" -and (Installed) -eq "99.0.0")
Check "unless somebody wants to go back" ((Run $Setup "--silent --older") -eq 0 -and (Installed) -eq $this)

"== start"
Check "starts and draws" ((Run $program "--size 1280x800" "open files; wait 1; shot $Pictures\installed.png") -eq 0 -and (Test-Path "$Pictures\installed.png"))
Check "its own things in the usual place" (Test-Path "$data\*")

"== over a running one"
$p = Start-Process $program "--windowed" -PassThru -RedirectStandardError "$Pictures\running.txt"
$null = Window $p; Start-Sleep 3
Check "runs" (-not $p.HasExited)
Check "installs over it" ((Run $Setup "--silent") -eq 0)
Check "it runs on" (-not $p.HasExited)
Check "and is on the desktop as before" (Test-Path $links[1])
Check "it is not removed" ((Run $program "--uninstall --silent") -ne 0 -and (Test-Path $program) -and (Test-Path $key))
Stop-Process -Id $p.Id -ErrorAction SilentlyContinue; $null = $p.WaitForExit(10000)
Check "an old file is there" (Test-Path "$folder\*.old")
$p = Start-Process $program "--windowed" -PassThru -RedirectStandardError "$Pictures\running.txt"
Check "it is gone at the next start" (Until { -not (Test-Path "$folder\*.old") })
$null = Window $p; Stop-Process -Id $p.Id -ErrorAction SilentlyContinue; $null = $p.WaitForExit(10000)

"== remove, savegames stay"
New-Item -ItemType Directory -Force "$data\saves", "$data\cache\x" | Out-Null
Set-Content "$data\saves\mine.s4ms" "a savegame"; Set-Content "$data\cache\x\y" "a cache"
$line = (Get-ItemProperty $key).QuietUninstallString
$null = $line -match '^"([^"]+)" (.*)$'
Check "removes" ((Run $Matches[1] $Matches[2]) -eq 0)
Check "the folder is gone" (Until { -not (Test-Path $folder) })
Check "the entries are gone" (-not (Test-Path $key) -and -not (Test-Path $links[0]) -and -not (Test-Path $links[1]))
Check "the savegame is there, the cache is not" ((Test-Path "$data\saves\mine.s4ms") -and -not (Test-Path "$data\cache"))
"        left: $((Files $data) -join ', ')"
Check "nothing in the folder for temporary files" (Until { -not (Get-ChildItem $env:TEMP -Filter "wusel-engine-*") })
Get-ChildItem $env:TEMP -Filter "wusel-engine-*" | ForEach-Object { "        $($_.Name)" }

"== remove with everything"
$null = Run $Setup "--silent --desktop"; $null = Run $Setup "--silent --no-desktop"
Check "no longer on the desktop" ((Test-Path $links[0]) -and -not (Test-Path $links[1]))
Check "removes, by the setup" ((Run $Setup "--uninstall --silent --all") -eq 0)
Check "all is gone at once" (-not (Test-Path $folder) -and -not (Test-Path $data) -and -not (Test-Path $key))

"== everything in one folder"
$strange = "$env:RUNNER_TEMP\Größe & mehr (1)"
$share = "\\localhost\$($env:RUNNER_TEMP -replace ':', '$')\net share"
foreach ($to in $strange, $share) {
  Check "into $to" ((Run $Setup "--silent --portable --to `"$to\Wusel Engine`"") -eq 0)
  Check "starts there" ((Run "$to\Wusel Engine\wusel-engine.exe" "--size 1280x800" "open options; wait 1; shot $Pictures\portable.png") -eq 0)
  Check "keeps its things there" (Test-Path "$to\Wusel Engine\portable\*")
  Check "and nowhere else" (-not (Test-Path $data) -and -not (Test-Path $key))
}

"== where nothing can be written"
$closed = "$env:RUNNER_TEMP\closed"
New-Item -ItemType Directory -Force $closed | Out-Null
icacls $closed /deny "$($env:USERNAME):(W,AD,WD)" | Out-Null
Check "says so" ((Run $Setup "--silent --to `"$closed\Wusel Engine`"") -ne 0 -and -not (Test-Path $key))
icacls $closed /remove:d $env:USERNAME | Out-Null

"== with the window"
$p = Start-Process $Setup -PassThru -RedirectStandardError "$Pictures\window.txt"
Check "a window" (Window $p)
Start-Sleep 8
Screen "setup"
Check "nothing is written before somebody has chosen" (-not (Test-Path $data) -and -not (Test-Path $folder))
Enter $p
Check "the Enter key installs" (Until { Test-Path $key } 60)
# (the carrier is on his way for a moment; then the large button starts the program)
Start-Sleep 4
Screen "done"
Check "and it waits for the player" (-not $p.HasExited)
Enter $p
Check "the second time it starts the program, and the setup ends" (Until { $p.HasExited } 60)
$null = Until { Get-Process wusel-engine -ErrorAction SilentlyContinue } 20
Start-Sleep 10
Screen "after"
$now = Get-Process wusel-engine -ErrorAction SilentlyContinue
Check "and has started" ($null -ne $now)
$now | Stop-Process -ErrorAction SilentlyContinue; Start-Sleep 1
$p = Start-Process $program "--uninstall" -PassThru -RedirectStandardError "$Pictures\remove.txt"
$null = Window $p; Start-Sleep 8
Screen "remove"
Stop-Process -Id $p.Id -ErrorAction SilentlyContinue
$null = Run $Setup "--uninstall --silent --all"

"== a newer version is there"
# (this very program again, as the package of a made-up release on this computer)
$made = "$env:RUNNER_TEMP\made up"
$name = "wusel-engine-99.0.0-windows-x86_64"
New-Item -ItemType Directory -Force "$made\$name" | Out-Null
Copy-Item $Setup "$made\$name\wusel-engine.exe"
Compress-Archive -Path "$made\$name" -DestinationPath "$made\$name.zip"
$at = "http://127.0.0.1:47912"
[IO.File]::WriteAllText("$made\SHA256SUMS", "$((Get-FileHash "$made\$name.zip").Hash.ToLower())  $name.zip`n")
$assets = "$name.zip", "SHA256SUMS" | ForEach-Object { @{ name = $_; size = (Get-Item "$made\$_").Length; browser_download_url = "$at/good/$_" } }
[IO.File]::WriteAllText("$made\latest.json", (@{ tag_name = "v99.0.0"; body = "### New`n- a well"; assets = @($assets) } | ConvertTo-Json -Depth 5))
$server = Start-Process python "-u `"$PSScriptRoot\made-up-release.py`" 47912 `"$made`"" -PassThru -NoNewWindow -RedirectStandardOutput "$Pictures\server.txt"
$null = Until { try { (Invoke-WebRequest "$at/good/SHA256SUMS").StatusCode -eq 200 } catch { $false } }
$env:WUSEL_RELEASES = $at
$p = Start-Process $Setup -PassThru -RedirectStandardError "$Pictures\newer.txt"
$null = Window $p; Start-Sleep 8
Screen "newer"
Enter $p
Check "that one is loaded and installs itself" ((Until { Test-Path $key } 90) -and (Get-Content -Raw "$Pictures\server.txt") -match "GET /good/$name.zip")
Start-Sleep 4
Screen "newer-done"
$server.Kill()
Remove-Item Env:WUSEL_RELEASES
# (closed, not killed: it takes its own folder away when it ends)
$p.Refresh(); $null = $p.CloseMainWindow(); $null = $p.WaitForExit(10000)
Check "with its entry in the start menu" (Test-Path $links[0])
$null = Run $Setup "--uninstall --silent --all"
Check "nothing of it is left" (Until { -not (Test-Path $folder) -and -not (Get-ChildItem $env:TEMP -Filter "wusel-engine-*") })

"== unpacked among the downloads"
$loads = "$env:USERPROFILE\Downloads\wusel-engine-0.5.0-windows"
New-Item -ItemType Directory -Force $loads | Out-Null
Copy-Item $Setup "$loads\wusel-engine.exe"; Set-Content "$loads\NOTICE.md" "as in the ZIP"
$p = Start-Process "$loads\wusel-engine.exe" -PassThru -RedirectStandardError "$Pictures\downloads.txt"
$null = Window $p; Start-Sleep 8
Screen "downloads"
Check "asks before it writes anything" (-not $p.HasExited -and -not (Test-Path $data) -and -not (Test-Path "$loads\portable"))
Enter $p
Check "installs from there" (Until { Test-Path $key } 60)
Start-Sleep 4
Enter $p
Check "and ends" (Until { $p.HasExited } 60)
$null = Until { Get-Process wusel-engine -ErrorAction SilentlyContinue } 20
Get-Process wusel-engine -ErrorAction SilentlyContinue | Stop-Process; Start-Sleep 1
$null = Run $Setup "--uninstall --silent --all"
Remove-Item -Recurse -Force $loads

""
if ($script:bad) { "$($script:bad) mistakes"; exit 1 }
"all is well"
