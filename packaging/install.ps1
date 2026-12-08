param(
    [string]$Destination = (Join-Path $env:LOCALAPPDATA 'Programs\Winamp Craft'),
    [switch]$Isolated,
    [string]$RegistryRoot = '',
    # Used by the setup wizard: no message boxes, and the options the person chose.
    [switch]$Quiet,
    [bool]$StartMenu = $true,
    [bool]$DesktopShortcut = $false,
    [bool]$OpenWith = $true
)
$ErrorActionPreference = 'Stop'
try {
    $Destination = [IO.Path]::GetFullPath($Destination)
    $default = [IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'Programs\Winamp Craft'))
    if (!$Isolated -and $Destination -ne $default) { throw 'Unexpected install directory.' }
    $versionFile = Join-Path $PSScriptRoot 'version.txt'
    $version = if (Test-Path -LiteralPath $versionFile) { (Get-Content -LiteralPath $versionFile -Raw).Trim() } else { '0.0.0' }
    New-Item -ItemType Directory -Path $Destination -Force | Out-Null
    foreach ($name in @('Winamp Craft.exe', 'README.txt', 'RELEASE_NOTES.md', 'THIRD_PARTY_NOTICES.txt', 'THIRD_PARTY_LICENSES.txt', 'KARAOKE.md', 'karaoke-setup.ps1', 'uninstall.ps1', 'associations.ps1', 'LICENSE.txt', 'winamp-craft.ico', 'version.txt')) {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination (Join-Path $Destination $name) -Force
    }
    $exe = Join-Path $Destination 'Winamp Craft.exe'
    . (Join-Path $Destination 'associations.ps1')
    # Isolated checks may register into a throwaway registry key instead of the real one.
    if ($Isolated -and $RegistryRoot) { Register-WinampCraftFiles $exe $RegistryRoot }
    if (!$Isolated) {
        $shell = New-Object -ComObject WScript.Shell
        $places = @{ (Join-Path ([Environment]::GetFolderPath('Programs')) 'Winamp Craft.lnk') = $StartMenu; (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Winamp Craft.lnk') = $DesktopShortcut }
        foreach ($place in $places.GetEnumerator()) {
            if ($place.Value) {
                $shortcut = $shell.CreateShortcut($place.Key)
                $shortcut.TargetPath = $exe
                $shortcut.WorkingDirectory = $Destination
                $shortcut.IconLocation = "$exe,0"
                $shortcut.Description = 'Classic desktop music player'
                $shortcut.Save()
            } elseif (Test-Path -LiteralPath $place.Key) {
                # Only a shortcut that points at this installation is ours to take away.
                if ($shell.CreateShortcut($place.Key).TargetPath -ieq $exe) { Remove-Item -LiteralPath $place.Key }
            }
        }
        $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\WinampCraft'
        New-Item -Path $key -Force | Out-Null
        $values = @{
            DisplayName = 'Winamp Craft'; DisplayVersion = $version; DisplayIcon = "$exe,0"
            Publisher = 'Winamp Craft'; InstallLocation = $Destination
            UninstallString = ('powershell.exe -NoProfile -ExecutionPolicy Bypass -File "{0}"' -f (Join-Path $Destination 'uninstall.ps1'))
        }
        foreach ($item in $values.GetEnumerator()) { New-ItemProperty -Path $key -Name $item.Key -Value $item.Value -PropertyType String -Force | Out-Null }
        New-ItemProperty -Path $key -Name 'NoModify' -Value 1 -PropertyType DWord -Force | Out-Null
        New-ItemProperty -Path $key -Name 'NoRepair' -Value 1 -PropertyType DWord -Force | Out-Null
        # "Open with Winamp Craft" for music and playlist files (current user only).
        if ($OpenWith) { Register-WinampCraftFiles $exe } else { Unregister-WinampCraftFiles }
        if (!$Quiet) {
            Add-Type -AssemblyName System.Windows.Forms
            [Windows.Forms.MessageBox]::Show('Winamp Craft is installed. Open it from the Start menu, or right-click a song and choose Open with > Winamp Craft. Existing settings and playlists are preserved.', 'Winamp Craft') | Out-Null
        }
    }
} catch {
    if (!$Isolated -and !$Quiet) { Add-Type -AssemblyName System.Windows.Forms; [Windows.Forms.MessageBox]::Show(('Installation failed: ' + $_.Exception.Message + ' Close the player before upgrading.'), 'Winamp Craft') | Out-Null }
    throw
}
