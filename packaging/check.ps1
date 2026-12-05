$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$payload = Join-Path $root 'dist\installer-payload'
$testRoot = [IO.Path]::GetFullPath((Join-Path $root 'target\install-check'))
if (!$testRoot.StartsWith([IO.Path]::GetFullPath((Join-Path $root 'target')) + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'Unsafe test directory' }
New-Item -ItemType Directory -Path $testRoot -Force | Out-Null
$settings = Join-Path $testRoot 'settings.json'
$sentinel = '{"volume":0.42,"tracks":[{"title":"Preserved user playlist"}]}'
Set-Content -LiteralPath $settings -Value $sentinel -NoNewline
& (Join-Path $payload 'install.ps1') -Destination $testRoot -Isolated
if (!(Test-Path -LiteralPath (Join-Path $testRoot 'Winamp Craft.exe'))) { throw 'Installation failed' }
& (Join-Path $payload 'install.ps1') -Destination $testRoot -Isolated
if ((Get-Content -LiteralPath $settings -Raw) -ne $sentinel) { throw 'Upgrade changed settings' }
& (Join-Path $testRoot 'uninstall.ps1') -Destination $testRoot -Isolated
if (Test-Path -LiteralPath (Join-Path $testRoot 'Winamp Craft.exe')) { throw 'Uninstall left player executable' }
if ((Get-Content -LiteralPath $settings -Raw) -ne $sentinel) { throw 'Uninstall changed settings' }
'PASS: isolated per-user payload install, upgrade preserves settings, uninstall removes program and preserves data. Shell registration and clean-machine setup remain manual.' | Set-Content -LiteralPath (Join-Path $root 'dist\install-check.txt')
