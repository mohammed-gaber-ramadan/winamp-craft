# Isolated library review evidence. Does not migrate the real profile or register Windows integration.
param([string]$Candidate='v0.5.0-rc1')
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
Set-Location -LiteralPath $root
$out=Join-Path $root "target\acceptance\$Candidate"
New-Item -ItemType Directory -Force -Path $out | Out-Null
$exe=Join-Path $root 'target\release\winamp-craft.exe'
$settings=Join-Path $root 'settings.json'
$before=if(Test-Path -LiteralPath $settings){(Get-FileHash -LiteralPath $settings -Algorithm SHA256).Hash}else{$null}
function Run-Player([string]$Arguments,[int]$Deadline=60000){
    $p=Start-Process -FilePath $exe -ArgumentList $Arguments -WindowStyle Hidden -PassThru
    if(!$p.WaitForExit($Deadline)){Stop-Process -Id $p.Id;throw "Timed out: $Arguments"}
    if($p.ExitCode -ne 0){throw "Player exited $($p.ExitCode): $Arguments"}
}
Run-Player "--library-benchmark target/acceptance/$Candidate/search-benchmark.json"
Run-Player "--screenshot target/acceptance/$Candidate/library-50k.png --library-ui-benchmark target/acceptance/$Candidate/native-frame-benchmark.json --language en"
Run-Player "--screenshot target/acceptance/$Candidate/classic.png --language en"
foreach($language in @('en','ar')){
    Run-Player "--screenshot target/acceptance/$Candidate/albums-$language.png --language $language --arabic-preview --show-albums"
    Run-Player "--screenshot target/acceptance/$Candidate/queue-$language.png --language $language --arabic-preview --show-queue"
    Run-Player "--screenshot target/acceptance/$Candidate/import-$language.png --show-import target/acceptance/$Candidate/import-fixture.m3u8 --language $language"
}
Run-Player '--audio-smoke-test'
Copy-Item -LiteralPath (Join-Path $root 'target\release\audio-smoke-test.txt') -Destination $out -Force
$baseline=Join-Path $root 'target\acceptance\v0.4.2-rc1\classic.png'
$classic=(Get-FileHash -LiteralPath (Join-Path $out 'classic.png') -Algorithm SHA256).Hash
$baselineHash=if(Test-Path -LiteralPath $baseline){(Get-FileHash -LiteralPath $baseline -Algorithm SHA256).Hash}else{$null}
if($baselineHash -and $classic -ne $baselineHash){throw 'Classic screenshot changed from the patch baseline'}
$after=if(Test-Path -LiteralPath $settings){(Get-FileHash -LiteralPath $settings -Algorithm SHA256).Hash}else{$null}
if($after -ne $before){throw 'Private checks changed app/settings.json'}
$manifest=[ordered]@{
    candidate=$Candidate
    base_commit='55ebc3e8a3d2e69a2e7dca409c7e71266bb4892e'
    state='Uncommitted local review candidate; no merge, push, tag or publication'
    exe_sha256=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
    classic_sha256=$classic.ToLowerInvariant()
    classic_equals_patch_baseline=($classic -eq $baselineHash)
    settings_unchanged=($before -eq $after)
    os=[Environment]::OSVersion.VersionString
    cpu=$env:PROCESSOR_IDENTIFIER
    hardware_note='CIM/volume queries denied by restricted account; total physical RAM and disk model are unverified'
    search=(Get-Content -LiteralPath (Join-Path $out 'search-benchmark.json') -Raw | ConvertFrom-Json)
    native_frame_probe=(Get-Content -LiteralPath (Join-Path $out 'native-frame-benchmark.json') -Raw | ConvertFrom-Json)
    open_acceptance=@('Physical 50000-track initial scan and peak memory','Physical keyboard/native-Apply to compositor-visible results','Album listening during physical indexing','Real removable root and mixed monitor DPI','All previously open v0.4.2 manual Windows integration checks')
}
$manifest | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $out 'candidate.json') -Encoding UTF8
$manifest | ConvertTo-Json -Depth 8
