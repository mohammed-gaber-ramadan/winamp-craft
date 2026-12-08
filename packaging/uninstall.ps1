param([string]$Destination = $PSScriptRoot, [switch]$Isolated, [string]$RegistryRoot = '')
$ErrorActionPreference = 'Stop'
$Destination = [IO.Path]::GetFullPath($Destination)
$expected = [IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'Programs\Winamp Craft'))
if (!$Isolated -and $Destination -ne $expected) { throw 'Unexpected uninstall directory. No files removed.' }
if (!$Isolated) {
    Add-Type -AssemblyName System.Windows.Forms
    if ([Windows.Forms.MessageBox]::Show('Uninstall Winamp Craft? Your music, settings and playlists will be kept.', 'Winamp Craft', 'YesNo') -ne 'Yes') { exit 0 }
}
# "Open with" entries first, while associations.ps1 is still installed. Only Winamp Craft's own
# keys and value names are removed; other programs' entries for the same file types stay.
$associations = Join-Path $Destination 'associations.ps1'
if (Test-Path -LiteralPath $associations) {
    . $associations
    if (!$Isolated) { Unregister-WinampCraftFiles } elseif ($RegistryRoot) { Unregister-WinampCraftFiles $RegistryRoot }
}
# Remove only the installed, explicitly named files. Never recursively delete user folders.
foreach ($name in @('Winamp Craft.exe', 'README.txt', 'RELEASE_NOTES.md', 'THIRD_PARTY_NOTICES.txt', 'THIRD_PARTY_LICENSES.txt', 'KARAOKE.md', 'karaoke-setup.ps1', 'uninstall.ps1', 'associations.ps1', 'LICENSE.txt', 'winamp-craft.ico', 'version.txt')) {
    $path = Join-Path $Destination $name
    if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Force }
}
if (!$Isolated) {
    foreach ($folder in @('Programs', 'Desktop')) {
        $shortcut = Join-Path ([Environment]::GetFolderPath($folder)) 'Winamp Craft.lnk'
        if (Test-Path -LiteralPath $shortcut) { Remove-Item -LiteralPath $shortcut }
    }
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\WinampCraft'
    if (Test-Path -LiteralPath $key) { Remove-Item -LiteralPath $key }
}
if (!(Get-ChildItem -LiteralPath $Destination -Force)) { Remove-Item -LiteralPath $Destination }
