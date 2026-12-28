# Installs the packaged app on this machine, opens it and checks that it finds a skill.
# For throwaway CI machines only: it writes into the real home folder.
param([Parameter(Mandatory)] [string] $Installer, [string] $Picture = "maski-windows.png")
$ErrorActionPreference = "Stop"

$skill = Join-Path $HOME ".claude\skills\thu-nghiem"
New-Item -ItemType Directory -Force $skill | Out-Null
"---`nname: thu-nghiem`ndescription: Dùng khi cần thử ứng dụng đã cài`n---`n`n# Thử`n" |
  Set-Content -NoNewline -Encoding utf8NoBOM (Join-Path $skill "SKILL.md")

$setup = Start-Process $Installer -ArgumentList "/S" -Wait -PassThru
if ($setup.ExitCode -ne 0) { throw "the installer ended with $($setup.ExitCode)" }
$app = Get-ChildItem (Join-Path $env:LOCALAPPDATA "Maski") -Filter *.exe | Where-Object Name -NotLike "unins*" | Select-Object -First 1
if (-not $app) { throw "the installer left no program behind" }

$run = Start-Process $app.FullName -PassThru
$database = Join-Path $env:APPDATA "Maski\v1\maski.db"
$found = 0
foreach ($n in 1..60) {
  Start-Sleep 1
  $run.Refresh()
  if ($run.HasExited) { throw "the app closed by itself with $($run.ExitCode)" }
  if (Test-Path $database) {
    # The page asks for the scan, so a scanned file means the window, the page and the core all work.
    $found = [int](python -c "import sqlite3,sys; print(sqlite3.connect(sys.argv[1]).execute('select count(*) from filecache').fetchone()[0])" $database)
    if ($found -gt 0 -and $run.MainWindowTitle) { break }
  }
}
Start-Sleep 3
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Native -Name Window -MemberDefinition @"
[StructLayout(LayoutKind.Sequential)] public struct Box { public int Left, Top, Right, Bottom; }
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Box box);
"@
$box = New-Object Native.Window+Box
[void][Native.Window]::GetWindowRect($run.MainWindowHandle, [ref]$box)
$free = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
$area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
function Save-Screen($name) {
  $image = New-Object System.Drawing.Bitmap $area.Width, $area.Height
  [System.Drawing.Graphics]::FromImage($image).CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
  $image.Save((Join-Path (Get-Location) $name))
}
Save-Screen $Picture
# On a machine that has just compiled the app, the taskbar can show a stand-in icon at first.
Start-Sleep 30
Save-Screen ($Picture -replace "\.png$", "-later.png")

"window: '$($run.MainWindowTitle)' $($box.Left),$($box.Top) to $($box.Right),$($box.Bottom) in $($free.Right)x$($free.Bottom), files scanned: $found, program: $($app.Name)"
Stop-Process $run
if ($found -eq 0) { throw "the app opened but scanned nothing" }
# Windows counts an invisible border of a few pixels as part of the window.
if ($box.Bottom -gt $free.Bottom + 12 -or $box.Right -gt $free.Right + 12 -or $box.Left -lt -12 -or $box.Top -lt -12) {
  throw "part of the window is outside the screen"
}
