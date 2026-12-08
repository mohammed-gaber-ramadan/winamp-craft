# Repeatable patch evidence; never registers or installs into the real user profile.
param([string]$Candidate='v0.4.2-rc1')
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
Set-Location -LiteralPath $root
$out=Join-Path $root "target\acceptance\$Candidate"
New-Item -ItemType Directory -Force -Path $out | Out-Null
$exe=Join-Path $root 'target\release\winamp-craft.exe'
function Run-Player([string]$Arguments,[int]$Deadline=45000){
    $p=Start-Process -FilePath $exe -ArgumentList $Arguments -WindowStyle Hidden -PassThru
    if(!$p.WaitForExit($Deadline)){Stop-Process -Id $p.Id;throw "Timed out: $Arguments"}
    if($p.ExitCode -ne 0){throw "Player exited $($p.ExitCode): $Arguments"}
}
Run-Player "--screenshot target/acceptance/$Candidate/classic.png --language en"
foreach($density in @('1','1.5','2')){
    foreach($language in @('en','ar')){
        foreach($mode in @('full','eq-hidden','playlist-hidden','mini','menu')){
            $flags=switch($mode){'eq-hidden'{'--hide-eq'} 'playlist-hidden'{'--hide-playlist'} 'mini'{'--mini'} 'menu'{'--show-menu'} default{''}}
            $shot="target/acceptance/$Candidate/$language-$density-$mode.png"
            Run-Player "--screenshot $shot --language $language --preview-density $density $flags"
            Write-Output "Captured $language / density $density / $mode"
        }
    }
}
Run-Player "--screenshot target/acceptance/$Candidate/arabic-library.png --language ar --arabic-preview --show-library"
Run-Player "--screenshot target/acceptance/$Candidate/arabic-search.png --language ar --arabic-preview --show-search"
Run-Player "--native-text-check target/acceptance/$Candidate/native-arabic.png"
Run-Player '--windows-integration-check' 100000
Copy-Item -LiteralPath (Join-Path $root 'target/release/windows-integration-check.txt') -Destination $out -Force
Run-Player '--audio-smoke-test'
Copy-Item -LiteralPath (Join-Path $root 'target/release/audio-smoke-test.txt') -Destination $out -Force
if(Test-Path -LiteralPath 'target/two-hour-original.wav'){
    Run-Player '--roadmap-smoke-test'
    Copy-Item -LiteralPath (Join-Path $root 'target/release/roadmap-smoke-test.txt') -Destination $out -Force
}
Run-Player '--feature-smoke-test'
Copy-Item -LiteralPath (Join-Path $root 'target/release/feature-smoke-test.txt') -Destination $out -Force
@{
    candidate=$Candidate
    sourceCommit=(& git -c "safe.directory=$($root.Replace('\','/'))" rev-parse HEAD)
    exeSha256=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
    operatingSystem=[Environment]::OSVersion.VersionString
    processor=$env:PROCESSOR_IDENTIFIER
    displayEvidence='1/1.5/2 are forced egui render density, NOT changed Windows display settings or a mixed-monitor test.'
    p0='OPEN: inspect diagnostics; clean-profile setup, real Explorer, hardware keys, removable output, actual Windows scaling/multi-monitor and Narrator remain manual.'
} | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $out 'environment.json') -Encoding UTF8
Write-Output "Evidence saved to $out. This script does not declare P0 acceptance."
