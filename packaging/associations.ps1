# "Open with Winamp Craft" for audio and playlist files, for the current Windows user only.
# Winamp Craft is offered in Explorer's "Open with" list and in Settings > Default apps; it never
# takes over a file type on its own. Uninstall removes only what this script added.
$AudioExtensions = @('.mp3', '.wav', '.flac', '.m4a', '.aac', '.wma', '.aiff', '.aif', '.ogg')
$PlaylistExtensions = @('.m3u', '.m3u8', '.pls')
$ProgIds = @{ Audio = 'WinampCraft.AudioFile'; Playlist = 'WinampCraft.Playlist' }

function Get-WinampCraftRegistration([string]$Exe, [string]$Root = 'HKCU:\Software') {
    $classes = "$Root\Classes"
    $open = '"{0}" "%1"' -f $Exe
    $icon = '"{0}",0' -f $Exe
    $entries = New-Object System.Collections.Generic.List[object]
    function Add-Entry($Key, $Name, $Value) { $entries.Add([pscustomobject]@{ Key = $Key; Name = $Name; Value = $Value }) }
    foreach ($kind in @(@{ Id = $ProgIds.Audio; Label = 'Audio file (Winamp Craft)'; Ext = $AudioExtensions }, @{ Id = $ProgIds.Playlist; Label = 'Playlist (Winamp Craft)'; Ext = $PlaylistExtensions })) {
        $prog = "$classes\$($kind.Id)"
        Add-Entry $prog '(default)' $kind.Label
        Add-Entry "$prog\DefaultIcon" '(default)' $icon
        Add-Entry "$prog\shell\open" 'FriendlyAppName' 'Winamp Craft'
        Add-Entry "$prog\shell\open\command" '(default)' $open
        foreach ($ext in $kind.Ext) {
            Add-Entry "$classes\$ext\OpenWithProgids" $kind.Id ''
            Add-Entry "$classes\Applications\Winamp Craft.exe\SupportedTypes" $ext ''
            Add-Entry "$classes\SystemFileAssociations\$ext\shell\WinampCraft.Open" '(default)' 'Open with Winamp Craft'
            Add-Entry "$classes\SystemFileAssociations\$ext\shell\WinampCraft.Open" 'Icon' $icon
            Add-Entry "$classes\SystemFileAssociations\$ext\shell\WinampCraft.Open\command" '(default)' $open
            Add-Entry "$Root\WinampCraft\Capabilities\FileAssociations" $ext $kind.Id
        }
    }
    Add-Entry "$classes\Applications\Winamp Craft.exe" 'FriendlyAppName' 'Winamp Craft'
    Add-Entry "$classes\Applications\Winamp Craft.exe\DefaultIcon" '(default)' $icon
    Add-Entry "$classes\Applications\Winamp Craft.exe\shell\open\command" '(default)' $open
    Add-Entry "$Root\WinampCraft\Capabilities" 'ApplicationName' 'Winamp Craft'
    Add-Entry "$Root\WinampCraft\Capabilities" 'ApplicationDescription' 'Classic desktop music player'
    Add-Entry "$Root\WinampCraft\Capabilities" 'ApplicationIcon' $icon
    $relative = ($Root -replace '^HKCU:\\', '') + '\WinampCraft\Capabilities'
    Add-Entry "$Root\RegisteredApplications" 'Winamp Craft' $relative
    return $entries
}

function Send-AssociationChanged {
    if (-not ('WinampCraft.Shell' -as [type])) {
        Add-Type -Namespace WinampCraft -Name Shell -MemberDefinition '[DllImport("shell32.dll")] public static extern void SHChangeNotify(int eventId, uint flags, System.IntPtr a, System.IntPtr b);'
    }
    [WinampCraft.Shell]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
}

function Register-WinampCraftFiles([string]$Exe, [string]$Root = 'HKCU:\Software') {
    foreach ($entry in Get-WinampCraftRegistration $Exe $Root) {
        # Never recreate a key that exists: other programs keep their values under .mp3 and friends.
        if (!(Test-Path -LiteralPath $entry.Key)) { New-Item -Path $entry.Key -Force | Out-Null }
        Set-ItemProperty -LiteralPath $entry.Key -Name $entry.Name -Value $entry.Value
    }
    if ($Root -eq 'HKCU:\Software') { Send-AssociationChanged }
}

function Unregister-WinampCraftFiles([string]$Root = 'HKCU:\Software') {
    $classes = "$Root\Classes"
    foreach ($key in @("$classes\$($ProgIds.Audio)", "$classes\$($ProgIds.Playlist)", "$classes\Applications\Winamp Craft.exe", "$Root\WinampCraft")) {
        if (Test-Path -LiteralPath $key) { Remove-Item -LiteralPath $key -Recurse -Force }
    }
    foreach ($ext in $AudioExtensions + $PlaylistExtensions) {
        $verb = "$classes\SystemFileAssociations\$ext\shell\WinampCraft.Open"
        if (Test-Path -LiteralPath $verb) { Remove-Item -LiteralPath $verb -Recurse -Force }
        $with = "$classes\$ext\OpenWithProgids"
        if (Test-Path -LiteralPath $with) {
            foreach ($id in $ProgIds.Values) { Remove-ItemProperty -LiteralPath $with -Name $id -ErrorAction SilentlyContinue }
        }
    }
    if (Test-Path -LiteralPath "$Root\RegisteredApplications") { Remove-ItemProperty -LiteralPath "$Root\RegisteredApplications" -Name 'Winamp Craft' -ErrorAction SilentlyContinue }
    if ($Root -eq 'HKCU:\Software') { Send-AssociationChanged }
}
