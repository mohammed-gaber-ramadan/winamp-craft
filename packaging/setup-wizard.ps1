# Winamp Craft setup: a step-by-step Windows installer (per user, no administrator rights).
# Welcome / update -> Options -> Karaoke -> Installing -> Finished.
# -Preview opens a page without installing anything (used to check the wizard's look).
param([int]$Preview = -1)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()
Add-Type -Namespace WinampCraftSetup -Name Native -MemberDefinition @'
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern System.IntPtr FindWindow(string cls, string title);
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr hwnd, uint msg, System.IntPtr w, System.IntPtr l);
'@

$here = $PSScriptRoot
$version = (Get-Content -LiteralPath (Join-Path $here 'version.txt') -Raw).Trim()
$target = Join-Path $env:LOCALAPPDATA 'Programs\Winamp Craft'
$exe = Join-Path $target 'Winamp Craft.exe'
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\WinampCraft'
$existing = Get-ItemProperty -LiteralPath $uninstallKey -ErrorAction SilentlyContinue
$installedVersion = if ($existing -and (Test-Path -LiteralPath $exe)) { [string]$existing.DisplayVersion } else { $null }
$karaokeRoot = Join-Path $env:LOCALAPPDATA 'Winamp Craft\karaoke'

function Test-KaraokeFolder([string]$Folder) {
    $Folder -and (Test-Path -LiteralPath (Join-Path $Folder 'karaoke-runtime\Scripts\python.exe')) -and (Test-Path -LiteralPath (Join-Path $Folder 'karaoke-models\955717e8.th'))
}
# Karaoke components already on this PC, in the places the player itself looks.
function Find-Karaoke {
    foreach ($kind in @('gpu', 'cpu')) {
        $record = Join-Path $karaokeRoot "$kind.json"
        if (Test-Path -LiteralPath $record) {
            try { $folder = Get-Content -LiteralPath $record -Raw | ConvertFrom-Json; if (Test-KaraokeFolder $folder) { return @{ Kind = $kind; Folder = $folder } } } catch { }
        }
        $manual = Join-Path $karaokeRoot "manual-$kind"
        if (Test-KaraokeFolder $manual) { return @{ Kind = $kind; Folder = $manual } }
    }
    return $null
}
$karaoke = Find-Karaoke
$gpuName = $null
try { $smi = & nvidia-smi.exe --query-gpu=name --format=csv,noheader 2>$null; if ($LASTEXITCODE -eq 0 -and $smi) { $gpuName = ($smi | Select-Object -First 1).Trim() } } catch { }

# ---------------------------------------------------------------------------------------------
# Window
$form = New-Object Windows.Forms.Form
$form.Text = 'Winamp Craft Setup'
$form.ClientSize = New-Object Drawing.Size(640, 430)
$form.FormBorderStyle = 'FixedDialog'; $form.MaximizeBox = $false; $form.StartPosition = 'CenterScreen'
$form.Font = New-Object Drawing.Font('Segoe UI', 9.5)
$form.BackColor = [Drawing.Color]::White
$payloadExe = Join-Path $here 'Winamp Craft.exe'
try { $form.Icon = [Drawing.Icon]::ExtractAssociatedIcon($payloadExe) } catch { }

$banner = New-Object Windows.Forms.Panel
$banner.SetBounds(0, 0, 170, 380); $banner.BackColor = [Drawing.Color]::FromArgb(37, 37, 56)
$form.Controls.Add($banner)
$logo = New-Object Windows.Forms.PictureBox
$logo.SetBounds(37, 40, 96, 96); $logo.SizeMode = 'Zoom'
try { $logo.Image = (New-Object Drawing.Icon((Join-Path $here 'winamp-craft.ico'), 256, 256)).ToBitmap() } catch { }
$banner.Controls.Add($logo)
$brand = New-Object Windows.Forms.Label
$brand.Text = "Winamp Craft`n$version"; $brand.ForeColor = [Drawing.Color]::FromArgb(226, 203, 125)
$brand.Font = New-Object Drawing.Font('Segoe UI Semibold', 13); $brand.TextAlign = 'MiddleCenter'
$brand.SetBounds(0, 150, 170, 60); $banner.Controls.Add($brand)
$steps = New-Object Windows.Forms.Label
$steps.ForeColor = [Drawing.Color]::FromArgb(174, 179, 197); $steps.Font = New-Object Drawing.Font('Segoe UI', 9); $steps.SetBounds(20, 222, 145, 155); $banner.Controls.Add($steps)

$line = New-Object Windows.Forms.Label
$line.SetBounds(0, 380, 640, 1); $line.BackColor = [Drawing.Color]::FromArgb(220, 220, 220); $form.Controls.Add($line)
$back = New-Object Windows.Forms.Button; $back.Text = '< Back'; $back.SetBounds(358, 392, 85, 28)
$next = New-Object Windows.Forms.Button; $next.Text = 'Next >'; $next.SetBounds(448, 392, 85, 28)
$cancel = New-Object Windows.Forms.Button; $cancel.Text = 'Cancel'; $cancel.SetBounds(543, 392, 85, 28)
$form.Controls.AddRange(@($back, $next, $cancel))
$form.AcceptButton = $next

function New-Page([string]$Title, [string]$Subtitle) {
    $page = New-Object Windows.Forms.Panel
    $page.SetBounds(190, 18, 432, 355); $page.Visible = $false
    $t = New-Object Windows.Forms.Label; $t.Text = $Title; $t.Font = New-Object Drawing.Font('Segoe UI Semibold', 14); $t.SetBounds(0, 0, 432, 32)
    $s = New-Object Windows.Forms.Label; $s.Text = $Subtitle; $s.ForeColor = [Drawing.Color]::DimGray; $s.SetBounds(0, 34, 432, 40)
    $page.Controls.AddRange(@($t, $s))
    $form.Controls.Add($page)
    return $page
}
function Add-Text($Page, [string]$Text, [int]$Y, [int]$Height = 40, [bool]$Bold = $false) {
    $l = New-Object Windows.Forms.Label; $l.Text = $Text; $l.SetBounds(0, $Y, 432, $Height)
    if ($Bold) { $l.Font = New-Object Drawing.Font('Segoe UI Semibold', 9.5) }
    $Page.Controls.Add($l); return $l
}

# 1. Welcome or update
$mode = if (!$installedVersion) { 'install' } else {
    try { if ([version]$installedVersion -lt [version]$version) { 'update' } elseif ([version]$installedVersion -eq [version]$version) { 'repair' } else { 'older' } } catch { 'update' }
}
$welcomeTitle = @{ install = 'Welcome to Winamp Craft'; update = 'Update Winamp Craft'; repair = 'Repair Winamp Craft'; older = 'A newer Winamp Craft is installed' }[$mode]
$welcome = New-Page $welcomeTitle 'A classic desktop music player for Windows.'
$welcomeText = switch ($mode) {
    'install' { "Setup will install Winamp Craft $version for your Windows account. No administrator rights are needed.`n`nClick Next to choose your options." }
    'update' { "Winamp Craft $installedVersion is installed on this PC.`n`nSetup will update it to $version. Your music, playlists, library and settings are kept, and a copy of your settings is saved first.`n`nClick Next to continue." }
    'repair' { "Winamp Craft $version is already installed.`n`nSetup can reinstall it, for example to repair a damaged installation or change the options below. Your music, playlists and settings are kept." }
    'older' { "Winamp Craft $installedVersion is installed, which is newer than this setup ($version).`n`nInstalling an older version is not recommended. You can continue anyway; your settings are kept." }
}
Add-Text $welcome $welcomeText 90 200 | Out-Null

# 2. Options
$options = New-Page 'Choose options' "Winamp Craft will be installed in your user folder:`n$target"
$startMenu = New-Object Windows.Forms.CheckBox; $startMenu.Text = 'Add Winamp Craft to the Start menu'; $startMenu.Checked = $true; $startMenu.SetBounds(0, 95, 432, 26)
$desktop = New-Object Windows.Forms.CheckBox; $desktop.Text = 'Create a desktop shortcut'; $desktop.SetBounds(0, 125, 432, 26)
$desktop.Checked = Test-Path -LiteralPath (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Winamp Craft.lnk')
$openWith = New-Object Windows.Forms.CheckBox; $openWith.Text = 'Offer "Open with Winamp Craft" for music and playlist files'; $openWith.Checked = $true; $openWith.SetBounds(0, 155, 432, 26)
$openWithNote = Add-Text $options "Adds Winamp Craft to File Explorer's Open with list and right-click menu for MP3, FLAC, WAV, M4A, AAC, WMA, AIFF, OGG, M3U and PLS. Your current default player is not changed." 183 50
$openWithNote.ForeColor = [Drawing.Color]::DimGray; $openWithNote.Padding = New-Object Windows.Forms.Padding(18, 0, 0, 0)
$options.Controls.AddRange(@($startMenu, $desktop, $openWith))

# 3. Karaoke
$karaokePage = New-Page 'Karaoke (optional)' 'Karaoke lowers or removes the singer''s voice. It needs extra components that are downloaded once.'
$kNone = New-Object Windows.Forms.RadioButton; $kNone.SetBounds(0, 85, 432, 26)
$kCpu = New-Object Windows.Forms.RadioButton; $kCpu.SetBounds(0, 158, 432, 26); $kCpu.Text = 'Download Karaoke for the processor (CPU)'
$kCpuNote = Add-Text $karaokePage 'Works on any PC. About 0.5-0.7 GB download; keep 2 GB free. Preparing a song takes a few minutes.' 184 34
$kGpu = New-Object Windows.Forms.RadioButton; $kGpu.SetBounds(0, 222, 432, 26); $kGpu.Text = 'Download Karaoke for NVIDIA graphics (GPU)'
$kGpuNote = Add-Text $karaokePage '' 248 34
foreach ($n in @($kCpuNote, $kGpuNote)) { $n.ForeColor = [Drawing.Color]::DimGray; $n.Padding = New-Object Windows.Forms.Padding(18, 0, 0, 0) }
if ($gpuName) { $kGpuNote.Text = "Much faster. Found: $gpuName. About 3 GB download; keep 6 GB free." }
else { $kGpuNote.Text = 'No NVIDIA graphics card was found on this PC.'; $kGpu.Enabled = $false }
if ($karaoke) {
    $kNone.Text = 'Keep the Karaoke components already on this PC (no download)'
    $found = Add-Text $karaokePage ("Already installed: Karaoke for {0}. Nothing needs to be downloaded again." -f $(if ($karaoke.Kind -eq 'gpu') { 'NVIDIA graphics (also works on the processor)' } else { 'the processor' })) 111 42 $true
    $found.ForeColor = [Drawing.Color]::FromArgb(16, 124, 16); $found.Padding = New-Object Windows.Forms.Padding(18, 0, 0, 0)
    $kCpu.Text += ' again'; $kGpu.Text += ' again'
} else {
    $kNone.Text = 'Not now (you can add Karaoke later from the player''s Karaoke window)'
}
$kNone.Checked = $true
$karaokePage.Controls.AddRange(@($kNone, $kCpu, $kGpu))
Add-Text $karaokePage 'Downloads come from Python, PyTorch and Meta''s Demucs project. Your music never leaves this PC.' 300 40 | Out-Null

# 4. Installing
$progressPage = New-Page 'Installing' 'Please wait while Winamp Craft is set up.'
$status = Add-Text $progressPage 'Starting...' 95 40
$bar = New-Object Windows.Forms.ProgressBar; $bar.SetBounds(0, 140, 432, 22); $bar.Maximum = 100
$detail = Add-Text $progressPage '' 170 120; $detail.ForeColor = [Drawing.Color]::DimGray
$progressPage.Controls.Add($bar)

# 5. Finished
$donePage = New-Page 'Winamp Craft is ready' ''
$doneText = Add-Text $donePage '' 60 150
$launch = New-Object Windows.Forms.CheckBox; $launch.Text = 'Start Winamp Craft now'; $launch.Checked = $true; $launch.SetBounds(0, 230, 432, 26)
$donePage.Controls.Add($launch)

$pages = @($welcome, $options, $karaokePage, $progressPage, $donePage)
$names = @('Welcome', 'Options', 'Karaoke', 'Installing', 'Finished')
$script:index = 0
function Show-Page([int]$i) {
    $script:index = $i
    for ($p = 0; $p -lt $pages.Count; $p++) { $pages[$p].Visible = ($p -eq $i) }
    $steps.Text = (0..($names.Count - 1) | ForEach-Object { if ($_ -eq $i) { '>  ' + $names[$_] } else { '    ' + $names[$_] } }) -join "`n`n"
    $back.Enabled = $i -in 1, 2
    $next.Text = switch ($i) { 2 { if ($mode -eq 'install') { 'Install' } else { 'Update' } } 4 { 'Finish' } default { 'Next >' } }
    $next.Enabled = $i -ne 3
    $cancel.Enabled = $i -ne 4
}

# ---------------------------------------------------------------------------------------------
# Work
$script:job = $null
$script:log = $null
function Stop-RunningPlayer {
    $running = Get-Process -Name 'Winamp Craft' -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path -ieq $exe }
    if (!$running) { return $true }
    $answer = [Windows.Forms.MessageBox]::Show('Winamp Craft is running. Close it now so it can be updated? Your playlist and settings are saved first.', 'Winamp Craft Setup', 'OKCancel', 'Question')
    if ($answer -ne 'OK') { return $false }
    # Ask the player to exit through its own notification-area command, so it saves everything.
    $tray = [WinampCraftSetup.Native]::FindWindow('WinampCraftTray', 'Winamp Craft notification icon')
    if ($tray -ne [IntPtr]::Zero) { [void][WinampCraftSetup.Native]::PostMessage($tray, 0x0111, [IntPtr]5, [IntPtr]::Zero) }
    foreach ($p in $running) { if (!$p.WaitForExit(8000)) { $p.Kill(); $p.WaitForExit(3000) | Out-Null } }
    return $true
}
function Install-Files {
    $status.Text = 'Copying Winamp Craft...'; $bar.Value = 10; $form.Refresh()
    # Keep a copy of the settings before an update.
    $settings = Join-Path $env:APPDATA 'Winamp Craft\settings.json'
    if ($installedVersion -and (Test-Path -LiteralPath $settings)) {
        $backups = Join-Path $env:APPDATA 'Winamp Craft\backups'
        New-Item -ItemType Directory -Path $backups -Force | Out-Null
        Copy-Item -LiteralPath $settings -Destination (Join-Path $backups ("settings before update to {0} {1}.json" -f $version, (Get-Date -Format 'yyyy-MM-dd HH.mm.ss'))) -Force
    }
    $installArgs = @{ Quiet = $true; StartMenu = $startMenu.Checked; DesktopShortcut = $desktop.Checked; OpenWith = $openWith.Checked }
    & (Join-Path $here 'install.ps1') @installArgs
    $bar.Value = 40
}
function Start-Karaoke([bool]$Gpu) {
    $script:log = Join-Path $env:TEMP ("winamp-craft-karaoke-{0}.log" -f [guid]::NewGuid())
    $setupArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $target 'karaoke-setup.ps1'))
    if ($Gpu) { $setupArgs += '-Cuda' }
    if ($karaoke) { $setupArgs += @('-SeedModel', (Join-Path $karaoke.Folder 'karaoke-models\955717e8.th')) }
    $script:job = Start-Process -FilePath 'powershell.exe' -ArgumentList $setupArgs -WindowStyle Hidden -PassThru -RedirectStandardOutput $script:log -RedirectStandardError ($script:log + '.err')
    $status.Text = if ($Gpu) { 'Downloading Karaoke for NVIDIA graphics (about 3 GB)...' } else { 'Downloading Karaoke for the processor (about 0.5-0.7 GB)...' }
    $detail.Text = 'This can take a while on a slow connection. You can cancel; Winamp Craft itself is already installed.'
    $cancel.Enabled = $true
    $timer.Start()
}
$timer = New-Object Windows.Forms.Timer; $timer.Interval = 400
$timer.Add_Tick({
    if (!$script:job) { $timer.Stop(); return }
    try {
        $last = Get-Content -LiteralPath $script:log -Tail 1 -ErrorAction SilentlyContinue
        if ($last) { $info = $last | ConvertFrom-Json; if ($info.message) { $detail.Text = $info.message }; if ($info.percent -ge 0) { $bar.Value = [Math]::Min(99, 40 + [int]($info.percent * 0.59)) } }
    } catch { }
    if ($script:job.HasExited) {
        $timer.Stop()
        $ok = $script:job.ExitCode -eq 0
        $script:job = $null
        if ($ok) { Finish 'Karaoke is set up and ready. In the player, open Karaoke from the button above the song title.' }
        else {
            $err = Get-Content -LiteralPath ($script:log + '.err') -Tail 3 -ErrorAction SilentlyContinue
            Finish ("Winamp Craft is installed, but the Karaoke download didn't finish. You can try again later from the player's Karaoke window.`n`n{0}" -f ($err -join ' '))
        }
    }
})
function Finish([string]$Extra) {
    $bar.Value = 100
    $verb = if ($mode -eq 'install') { 'installed' } else { 'updated' }
    $doneText.Text = "Winamp Craft $version is $verb.`n`nOpen it from the Start menu$(if ($desktop.Checked) { ' or the desktop shortcut' })$(if ($openWith.Checked) { ', or right-click a song and choose Open with > Winamp Craft' }).`n`n$Extra"
    Show-Page 4
}
function Start-Install {
    Show-Page 3
    if (!(Stop-RunningPlayer)) { Show-Page 2; return }
    try { Install-Files } catch {
        [Windows.Forms.MessageBox]::Show("Setup could not finish: $($_.Exception.Message)", 'Winamp Craft Setup', 'OK', 'Error') | Out-Null
        Show-Page 2; return
    }
    if ($kCpu.Checked) { Start-Karaoke $false }
    elseif ($kGpu.Checked) { Start-Karaoke $true }
    else { Finish $(if ($karaoke) { 'Karaoke components found on this PC are ready to use; nothing was downloaded.' } else { 'Karaoke can be added later from the player''s Karaoke window.' }) }
}

$next.Add_Click({
    switch ($script:index) {
        0 { Show-Page 1 }
        1 { Show-Page 2 }
        2 { Start-Install }
        4 { if ($launch.Checked -and (Test-Path -LiteralPath $exe)) { Start-Process -FilePath $exe -WorkingDirectory $target }; $form.Close() }
    }
})
$back.Add_Click({ if ($script:index -gt 0) { Show-Page ($script:index - 1) } })
$cancel.Add_Click({
    if ($script:job) {
        if ([Windows.Forms.MessageBox]::Show('Stop the Karaoke download? Winamp Craft itself stays installed.', 'Winamp Craft Setup', 'YesNo') -eq 'Yes') {
            & taskkill.exe /PID $script:job.Id /T /F | Out-Null
            $script:job = $null; $timer.Stop()
            Finish 'The Karaoke download was stopped. You can add Karaoke later from the player''s Karaoke window.'
        }
    } else { $form.Close() }
})
$form.Add_FormClosing({
    param($s, $e)
    if ($script:job) { $e.Cancel = $true; $cancel.PerformClick() }
})
if ($Preview -ge 0) { Show-Page $Preview; $next.Enabled = $false; $form.AcceptButton = $null } else { Show-Page 0 }
[void]$form.ShowDialog()
