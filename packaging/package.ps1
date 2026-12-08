param([string]$Configuration = 'release')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$dist = Join-Path $root 'dist'
$payload = Join-Path $dist 'installer-payload'
$portable = Join-Path $dist 'portable'
New-Item -ItemType Directory -Path $payload,$portable -Force | Out-Null
$exe = Join-Path $root "target\$Configuration\winamp-craft.exe"
if (!(Test-Path -LiteralPath $exe)) { throw "Build the $Configuration player first." }
foreach ($folder in @($payload,$portable)) {
    Copy-Item -LiteralPath $exe -Destination (Join-Path $folder 'Winamp Craft.exe') -Force
    Copy-Item -LiteralPath (Join-Path $root 'README.md') -Destination (Join-Path $folder 'README.txt') -Force
    Copy-Item -LiteralPath (Join-Path $root 'RELEASE_NOTES.md') -Destination $folder -Force
    foreach ($name in @('KARAOKE.md','karaoke-setup.ps1')) { Copy-Item -LiteralPath (Join-Path $root $name) -Destination $folder -Force }
    Copy-Item -LiteralPath (Join-Path $root 'THIRD_PARTY_NOTICES.txt') -Destination $folder -Force
    Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination (Join-Path $folder 'LICENSE.txt') -Force
}
Set-Content -LiteralPath (Join-Path $portable 'portable.txt') -Value 'Keep settings beside this executable.'
foreach ($name in @('install.ps1','uninstall.ps1','associations.ps1','setup-wizard.ps1')) { Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination $payload -Force }
Copy-Item -LiteralPath (Join-Path $root 'assets/winamp-craft.ico') -Destination $payload -Force
$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "([^"]+)"').Matches[0].Groups[1].Value
Set-Content -LiteralPath (Join-Path $payload 'version.txt') -Value $version -NoNewline -Encoding ASCII
$licenseFile = Join-Path $dist 'THIRD_PARTY_LICENSES.txt'
$cache = if (Test-Path -LiteralPath (Join-Path $root '.cargo-home')) { Join-Path $root '.cargo-home' } elseif ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$packages = Get-ChildItem -LiteralPath (Join-Path $cache 'registry/src') -Directory | ForEach-Object { Get-ChildItem -LiteralPath $_.FullName -Directory }
$licenses = New-Object Text.StringBuilder
foreach ($package in $packages) {
    $texts = Get-ChildItem -LiteralPath $package.FullName -File | Where-Object Name -Match '^(LICENSE|COPYING|NOTICE)'
    foreach ($file in $texts) { [void]$licenses.AppendLine("===== $($package.Name) / $($file.Name) ====="); [void]$licenses.AppendLine([IO.File]::ReadAllText($file.FullName)) }
}
[IO.File]::WriteAllText($licenseFile, $licenses.ToString())
foreach ($folder in @($payload,$portable)) { Copy-Item -LiteralPath $licenseFile -Destination $folder -Force }
$zip = Join-Path $dist "Winamp-Craft-$version-Portable.zip"
Compress-Archive -LiteralPath (Join-Path $portable 'Winamp Craft.exe'),(Join-Path $portable 'portable.txt'),(Join-Path $portable 'README.txt'),(Join-Path $portable 'RELEASE_NOTES.md'),(Join-Path $portable 'THIRD_PARTY_NOTICES.txt'),(Join-Path $portable 'THIRD_PARTY_LICENSES.txt'),(Join-Path $portable 'KARAOKE.md'),(Join-Path $portable 'karaoke-setup.ps1'),(Join-Path $portable 'LICENSE.txt') -DestinationPath $zip -Force
$setup = Join-Path $dist "Winamp-Craft-$version-Setup.exe"
$sed = @"
[Version]
Class=IEXPRESS
SEDVersion=3
[Options]
PackagePurpose=InstallApp
ShowInstallProgramWindow=0
HideExtractAnimation=1
UseLongFileName=1
InsideCompressed=0
CAB_FixedSize=0
CAB_ResvCodeSigning=0
RebootMode=N
InstallPrompt=
DisplayLicense=
FinishMessage=
TargetName=..\Winamp-Craft-$version-Setup.exe
FriendlyName=Winamp Craft
AppLaunched=powershell.exe -NoProfile -STA -WindowStyle Hidden -ExecutionPolicy Bypass -File setup-wizard.ps1
PostInstallCmd=<None>
AdminQuietInstCmd=
UserQuietInstCmd=
SourceFiles=SourceFiles
[Strings]
FILE0="Winamp Craft.exe"
FILE1="README.txt"
FILE2="THIRD_PARTY_NOTICES.txt"
FILE3="install.ps1"
FILE4="uninstall.ps1"
FILE5="THIRD_PARTY_LICENSES.txt"
FILE6="KARAOKE.md"
FILE7="karaoke-setup.ps1"
FILE8="associations.ps1"
FILE9="LICENSE.txt"
FILE10="setup-wizard.ps1"
FILE11="winamp-craft.ico"
FILE12="version.txt"
FILE13="RELEASE_NOTES.md"
[SourceFiles]
SourceFiles0=.\
[SourceFiles0]
%FILE0%=
%FILE1%=
%FILE2%=
%FILE3%=
%FILE4%=
%FILE5%=
%FILE6%=
%FILE7%=
%FILE8%=
%FILE9%=
%FILE10%=
%FILE11%=
%FILE12%=
%FILE13%=
"@
$sedPath = Join-Path $payload 'setup.sed'
Set-Content -LiteralPath $sedPath -Value $sed -Encoding ASCII
$process = Start-Process -FilePath (Join-Path $env:WINDIR 'System32\iexpress.exe') -WorkingDirectory $payload -ArgumentList "/N /Q setup.sed" -WindowStyle Hidden -Wait -PassThru
if ($process.ExitCode -ne 0 -or !(Test-Path -LiteralPath $setup)) { throw "IExpress failed: exit $($process.ExitCode)" }
Get-FileHash -LiteralPath $zip,$setup -Algorithm SHA256 |
    ForEach-Object { '{0}  {1}' -f $_.Hash.ToLowerInvariant(), [IO.Path]::GetFileName($_.Path) } |
    Set-Content -LiteralPath (Join-Path $dist 'SHA256SUMS.txt') -Encoding ASCII
Write-Output "Created $zip and $setup"
