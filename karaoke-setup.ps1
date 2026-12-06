param(
    [switch]$Cuda,
    [string]$PythonExe,
    [string]$Destination = $PSScriptRoot
)
$ErrorActionPreference = 'Stop'
$Destination = [IO.Path]::GetFullPath($Destination)
New-Item -ItemType Directory -Path $Destination -Force | Out-Null
$runtime = Join-Path $Destination 'karaoke-runtime'
if (!$PythonExe) {
    $PythonExe = (& py -3.11 -c 'import sys; print(sys.executable)')
    if ($LASTEXITCODE -ne 0 -or !$PythonExe) { throw 'Install 64-bit Python 3.11 or pass -PythonExe.' }
}
& $PythonExe -c 'import sys,struct; assert sys.version_info[:2] == (3,11) and struct.calcsize("P")==8, "64-bit Python 3.11 required"'
if ($LASTEXITCODE -ne 0) { throw 'Use 64-bit Python 3.11.' }
& $PythonExe -m venv $runtime
if ($LASTEXITCODE -ne 0) { throw 'Cannot create the private Karaoke runtime.' }
$python = Join-Path $runtime 'Scripts\python.exe'
$index = if ($Cuda) { 'https://download.pytorch.org/whl/cu121' } else { 'https://download.pytorch.org/whl/cpu' }
& $python -m pip install 'torch==2.5.1' 'torchaudio==2.5.1' --index-url $index
if ($LASTEXITCODE -ne 0) { throw 'PyTorch install failed. Check internet access and free space, then run setup again.' }
& $python -m pip install 'demucs==4.0.1' 'numpy==1.26.4'
if ($LASTEXITCODE -ne 0) { throw 'Demucs install failed. Check internet access and retry setup.' }
$models = Join-Path $Destination 'karaoke-models'
New-Item -ItemType Directory -Path $models -Force | Out-Null
$model = Join-Path $models '955717e8.th'
if (!(Test-Path -LiteralPath $model) -or !((Get-FileHash -LiteralPath $model -Algorithm SHA256).Hash.StartsWith('8726E21A'))) {
    $partial = Join-Path $models '955717e8.th.partial'
    Invoke-WebRequest -UseBasicParsing -Uri 'https://dl.fbaipublicfiles.com/demucs/hybrid_transformer/955717e8-8726e21a.th' -OutFile $partial
    if (!((Get-FileHash -LiteralPath $partial -Algorithm SHA256).Hash.StartsWith('8726E21A'))) { throw 'Model checksum failed; partial file preserved. Retry setup.' }
    Move-Item -LiteralPath $partial -Destination $model -Force
}
& $python -c 'import torch,demucs; print("Karaoke runtime ready. CUDA available:", torch.cuda.is_available())'
if ($LASTEXITCODE -ne 0) { throw 'Runtime validation failed.' }
Write-Output 'Setup complete. Reopen Karaoke and press Prepare / Retry. Actual inference backend will appear in its status.'
