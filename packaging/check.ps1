param([switch]$WithRegistry)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$payload = Join-Path $root 'dist\installer-payload'
$testRoot = [IO.Path]::GetFullPath((Join-Path $root 'target\install-check'))
if (!$testRoot.StartsWith([IO.Path]::GetFullPath((Join-Path $root 'target')) + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'Unsafe test directory' }
New-Item -ItemType Directory -Path $testRoot -Force | Out-Null
$settings = Join-Path $testRoot 'settings.json'
$sentinel = '{"volume":0.42,"tracks":[{"title":"Preserved user playlist"}]}'
Set-Content -LiteralPath $settings -Value $sentinel -NoNewline
# The setup wizard and the scripts it runs must parse in Windows PowerShell.
foreach ($script in @('setup-wizard.ps1', 'install.ps1', 'uninstall.ps1', 'associations.ps1')) {
    $errors = $null
    [void][System.Management.Automation.Language.Parser]::ParseFile((Join-Path $payload $script), [ref]$null, [ref]$errors)
    if ($errors) { throw "$script has errors: $($errors[0].Message)" }
}
foreach ($name in @('version.txt', 'winamp-craft.ico', 'setup-wizard.ps1')) { if (!(Test-Path -LiteralPath (Join-Path $payload $name))) { throw "Installer is missing $name" } }
& (Join-Path $payload 'install.ps1') -Destination $testRoot -Isolated
if (!(Test-Path -LiteralPath (Join-Path $testRoot 'Winamp Craft.exe'))) { throw 'Installation failed' }
if ((Get-Content -LiteralPath (Join-Path $testRoot 'version.txt') -Raw).Trim() -ne (Get-Content -LiteralPath (Join-Path $payload 'version.txt') -Raw).Trim()) { throw 'Installed version file is wrong' }
if (!(Test-Path -LiteralPath (Join-Path $testRoot 'associations.ps1'))) { throw 'Installation is missing the Open with registration' }
if ((Get-Content -LiteralPath (Join-Path $testRoot 'LICENSE.txt') -Raw) -ne (Get-Content -LiteralPath (Join-Path $root 'LICENSE') -Raw)) { throw 'Installed license does not match the project license' }
& (Join-Path $payload 'install.ps1') -Destination $testRoot -Isolated
if ((Get-Content -LiteralPath $settings -Raw) -ne $sentinel) { throw 'Upgrade changed settings' }

# "Open with Winamp Craft": every audio and playlist type gets a ProgID, an Open with entry, a
# right-click verb and a Default apps capability, all pointing at the installed player with "%1".
. (Join-Path $testRoot 'associations.ps1')
$exe = Join-Path $testRoot 'Winamp Craft.exe'
$plan = Get-WinampCraftRegistration $exe
$open = '"{0}" "%1"' -f $exe
foreach ($ext in $AudioExtensions + $PlaylistExtensions) {
    $id = if ($AudioExtensions -contains $ext) { 'WinampCraft.AudioFile' } else { 'WinampCraft.Playlist' }
    if (!($plan | Where-Object { $_.Key -eq "HKCU:\Software\Classes\$ext\OpenWithProgids" -and $_.Name -eq $id })) { throw "No Open with entry for $ext" }
    if (!($plan | Where-Object { $_.Key -eq "HKCU:\Software\Classes\SystemFileAssociations\$ext\shell\WinampCraft.Open\command" -and $_.Value -eq $open })) { throw "No right-click verb for $ext" }
}
if (($plan | Where-Object { $_.Key -like '*\shell\open\command' -and $_.Value -ne $open }).Count -gt 0) { throw 'An open command is wrong' }
if (($plan | Where-Object { $_.Key -eq 'HKCU:\Software\RegisteredApplications' }).Value -ne 'Software\WinampCraft\Capabilities') { throw 'Default apps registration is wrong' }
# Check the distributed files, not just the loose installer payload.
$version = (Get-Content -LiteralPath (Join-Path $payload 'version.txt') -Raw).Trim()
$expected = @("Winamp-Craft-$version-Portable.zip", "Winamp-Craft-$version-Setup.exe")
$lines = @(Get-Content -LiteralPath (Join-Path $root 'dist/SHA256SUMS.txt') | Where-Object { $_.Trim() })
if ($lines.Count -ne 2) { throw 'Expected exactly two package checksum entries' }
foreach ($line in $lines) {
    if ($line -notmatch '^([0-9a-fA-F]{64})  (.+)$') { throw 'Invalid checksum manifest line' }
    $hash = $Matches[1]; $name = $Matches[2]
    if ($name -notin $expected) { throw "Unexpected package filename: $name" }
    if ((Get-FileHash -LiteralPath (Join-Path $root "dist/$name") -Algorithm SHA256).Hash -ine $hash) { throw "Package checksum mismatch: $name" }
    $expected = @($expected | Where-Object { $_ -ne $name })
}
if ($expected.Count -ne 0) { throw 'Checksum manifest is missing a package' }
$portableCheck = Join-Path $testRoot ('portable-' + [Guid]::NewGuid().ToString('N'))
Expand-Archive -LiteralPath (Join-Path $root "dist/Winamp-Craft-$version-Portable.zip") -DestinationPath $portableCheck
foreach ($name in @('Winamp Craft.exe','portable.txt','LICENSE.txt','RELEASE_NOTES.md')) {
    if (!(Test-Path -LiteralPath (Join-Path $portableCheck $name))) { throw "Portable ZIP missing $name" }
}
if (Test-Path -LiteralPath (Join-Path $portableCheck 'settings.json')) { throw 'Portable ZIP includes user settings' }
if ((Get-FileHash -LiteralPath (Join-Path $portableCheck 'Winamp Craft.exe')).Hash -ne (Get-FileHash -LiteralPath (Join-Path $payload 'Winamp Craft.exe')).Hash) { throw 'Portable and installer executables differ' }
if ((Get-Content -LiteralPath (Join-Path $portableCheck 'LICENSE.txt') -Raw) -ne (Get-Content -LiteralPath (Join-Path $root 'LICENSE') -Raw)) { throw 'Portable license mismatch' }
foreach ($notesFolder in @($testRoot, $portableCheck)) {
    if ((Get-FileHash -LiteralPath (Join-Path $notesFolder 'RELEASE_NOTES.md')).Hash -ne (Get-FileHash -LiteralPath (Join-Path $root 'RELEASE_NOTES.md')).Hash) { throw 'Distributed release notes mismatch' }
}
$registry = 'Registry writes not run (use -WithRegistry).'
if ($WithRegistry) {
    # Register into a throwaway key under the current user, check it, then unregister.
    $regRoot = 'HKCU:\Software\WinampCraft-InstallCheck'
    New-Item -Path "$regRoot\Classes\.mp3\OpenWithProgids" -Force | Out-Null
    Set-ItemProperty -LiteralPath "$regRoot\Classes\.mp3\OpenWithProgids" -Name 'Other.Player' -Value ''
    Register-WinampCraftFiles $exe $regRoot
    foreach ($entry in Get-WinampCraftRegistration $exe $regRoot) {
        $actual = (Get-ItemProperty -LiteralPath $entry.Key -Name $entry.Name -ErrorAction SilentlyContinue).($entry.Name)
        if ($actual -ne $entry.Value) { throw "Association missing: $($entry.Key) $($entry.Name)" }
    }
    Unregister-WinampCraftFiles $regRoot
    foreach ($key in @("$regRoot\Classes\WinampCraft.AudioFile", "$regRoot\Classes\WinampCraft.Playlist", "$regRoot\Classes\Applications\Winamp Craft.exe", "$regRoot\WinampCraft", "$regRoot\Classes\SystemFileAssociations\.mp3\shell\WinampCraft.Open")) {
        if (Test-Path -LiteralPath $key) { throw "Unregister left $key" }
    }
    $left = Get-ItemProperty -LiteralPath "$regRoot\Classes\.mp3\OpenWithProgids"
    if ($null -ne $left.'WinampCraft.AudioFile' -or $left.'Other.Player' -ne '') { throw 'Unregister touched another program''s Open with entry' }
    Remove-Item -LiteralPath $regRoot -Recurse -Force
    $registry = 'Registry writes and removal checked in a throwaway key; other programs'' entries kept.'
}

& (Join-Path $testRoot 'uninstall.ps1') -Destination $testRoot -Isolated
if (Test-Path -LiteralPath (Join-Path $testRoot 'Winamp Craft.exe')) { throw 'Uninstall left player executable' }
if (Test-Path -LiteralPath (Join-Path $testRoot 'LICENSE.txt')) { throw 'Uninstall left project license' }
if (Test-Path -LiteralPath (Join-Path $testRoot 'RELEASE_NOTES.md')) { throw 'Uninstall left release notes' }
if ((Get-Content -LiteralPath $settings -Raw) -ne $sentinel) { throw 'Uninstall changed settings' }
"PASS: isolated per-user payload install, upgrade preserves settings, uninstall removes program and preserves data. Open with registration planned for $(($AudioExtensions + $PlaylistExtensions).Count) audio and playlist types. $registry Package checksums and portable contents verified. Clean-machine setup remains manual." | Set-Content -LiteralPath (Join-Path $root 'dist\install-check.txt')
