param([string]$Destination = (Join-Path $env:LOCALAPPDATA 'Programs\Winamp Craft'), [switch]$Isolated, [string]$RegistryRoot = '')
$ErrorActionPreference = 'Stop'
try {
    $Destination = [IO.Path]::GetFullPath($Destination)
    $default = [IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'Programs\Winamp Craft'))
    if (!$Isolated -and $Destination -ne $default) { throw 'Unexpected install directory.' }
    New-Item -ItemType Directory -Path $Destination -Force | Out-Null
    foreach ($name in @('Winamp Craft.exe', 'README.txt', 'THIRD_PARTY_NOTICES.txt', 'THIRD_PARTY_LICENSES.txt', 'KARAOKE.md', 'karaoke-setup.ps1', 'uninstall.ps1', 'associations.ps1', 'LICENSE.txt')) {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination (Join-Path $Destination $name) -Force
    }
    . (Join-Path $Destination 'associations.ps1')
    # Isolated checks may register into a throwaway registry key instead of the real one.
    if ($Isolated -and $RegistryRoot) { Register-WinampCraftFiles (Join-Path $Destination 'Winamp Craft.exe') $RegistryRoot }
    if (!$Isolated) {
        $shell = New-Object -ComObject WScript.Shell
        $shortcut = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'Winamp Craft.lnk'))
        $shortcut.TargetPath = Join-Path $Destination 'Winamp Craft.exe'
        $shortcut.WorkingDirectory = $Destination
        $shortcut.Save()
        $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\WinampCraft'
        New-Item -Path $key -Force | Out-Null
        $values = @{
            DisplayName = 'Winamp Craft'; DisplayVersion = '0.4.0'
            Publisher = 'Winamp Craft'; InstallLocation = $Destination
            UninstallString = ('powershell.exe -NoProfile -ExecutionPolicy Bypass -File "{0}"' -f (Join-Path $Destination 'uninstall.ps1'))
        }
        foreach ($item in $values.GetEnumerator()) { New-ItemProperty -Path $key -Name $item.Key -Value $item.Value -PropertyType String -Force | Out-Null }
        # "Open with Winamp Craft" for music and playlist files (current user only).
        Register-WinampCraftFiles (Join-Path $Destination 'Winamp Craft.exe')
        Add-Type -AssemblyName System.Windows.Forms
        [Windows.Forms.MessageBox]::Show('Winamp Craft is installed. Open it from the Start menu, or right-click a song and choose Open with > Winamp Craft. Existing settings and playlists are preserved.', 'Winamp Craft') | Out-Null
    }
} catch {
    if (!$Isolated) { Add-Type -AssemblyName System.Windows.Forms; [Windows.Forms.MessageBox]::Show(('Installation failed: ' + $_.Exception.Message + ' Close the player before upgrading.'), 'Winamp Craft') | Out-Null }
    throw
}
