param(
    [switch]$Cuda,
    [string]$PythonExe,
    [string]$Destination,
    [string]$VerifyScript,
    [string]$SeedModel
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
function Report([string]$Message, [double]$Percent = -1) {
    @{message=$Message; percent=$Percent} | ConvertTo-Json -Compress | Write-Output
}
function Download([string]$Url, [string]$Path, [string]$Label) {
    Add-Type -AssemblyName System.Net.Http
    $client = New-Object Net.Http.HttpClient
    $client.Timeout = [TimeSpan]::FromHours(1)
    try {
        $response = $client.GetAsync($Url, [Net.Http.HttpCompletionOption]::ResponseHeadersRead).GetAwaiter().GetResult()
        $response.EnsureSuccessStatusCode() | Out-Null
        $total = $response.Content.Headers.ContentLength
        $inputStream = $response.Content.ReadAsStreamAsync().GetAwaiter().GetResult()
        $outputStream = [IO.File]::Create($Path)
        try {
            $buffer = New-Object byte[] 131072
            $received = 0L
            $timer = [Diagnostics.Stopwatch]::StartNew()
            while (($count = $inputStream.Read($buffer, 0, $buffer.Length)) -gt 0) {
                $outputStream.Write($buffer, 0, $count)
                $received += $count
                if ($timer.ElapsedMilliseconds -gt 200) {
                    $percent = if ($total -gt 0) { 100.0 * $received / $total } else { -1 }
                    Report $Label $percent
                    $timer.Restart()
                }
            }
        } finally { $outputStream.Dispose(); $inputStream.Dispose(); $response.Dispose() }
    } finally { $client.Dispose() }
}
if (!$Destination) {
    $kind = if ($Cuda) { 'manual-gpu' } else { 'manual-cpu' }
    $Destination = Join-Path $env:LOCALAPPDATA ('Winamp Craft\karaoke\' + $kind)
}
$Destination = [IO.Path]::GetFullPath($Destination)
New-Item -ItemType Directory -Path $Destination -Force | Out-Null
$runtime = Join-Path $Destination 'karaoke-runtime'
Report 'Finding Python 3.11'
if (!$PythonExe) {
    if (Get-Command py -ErrorAction SilentlyContinue) {
        try {
            $candidate = (& py -3.11 -c 'import sys; print(sys.executable)' 2>$null)
            if ($LASTEXITCODE -eq 0 -and $candidate) { $PythonExe = $candidate }
        } catch { }
    }
    if (!$PythonExe) {
        Report 'Downloading private Python (about 20 MiB)'
        $archive = Join-Path $Destination 'python.zip'
        Download 'https://api.nuget.org/v3-flatcontainer/python/3.11.9/python.3.11.9.nupkg' $archive 'Downloading Python'
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory($archive, (Join-Path $Destination 'python'))
        $PythonExe = Join-Path $Destination 'python\tools\python.exe'
    }
}
& $PythonExe -c "import sys, struct; assert sys.version_info[:2] == (3, 11) and struct.calcsize('P') == 8, '64-bit Python 3.11 required'"
if ($LASTEXITCODE -ne 0) { throw 'Use 64-bit Python 3.11.' }
Report 'Creating private runtime'
& $PythonExe -m venv $runtime
if ($LASTEXITCODE -ne 0) { throw 'Cannot create the private Karaoke runtime.' }
$python = Join-Path $runtime 'Scripts\python.exe'
$index = if ($Cuda) { 'https://download.pytorch.org/whl/cu121' } else { 'https://download.pytorch.org/whl/cpu' }
Report 'Downloading and installing PyTorch'
& $python -m pip install --disable-pip-version-check 'torch==2.5.1' 'torchaudio==2.5.1' --index-url $index
if ($LASTEXITCODE -ne 0) { throw 'PyTorch install failed. Check internet access and free space, then retry setup.' }
Report 'Downloading and installing Demucs'
& $python -m pip install --disable-pip-version-check 'demucs==4.0.1' 'numpy==1.26.4'
if ($LASTEXITCODE -ne 0) { throw 'Demucs install failed. Check internet access and retry setup.' }
$models = Join-Path $Destination 'karaoke-models'
New-Item -ItemType Directory -Path $models -Force | Out-Null
$model = Join-Path $models '955717e8.th'
$expected = '8726E21A993978C7BA086D3872E7608D7D5BFCA646CA4ACA459FFDA844FAA8B4'
if ($SeedModel -and (Test-Path -LiteralPath $SeedModel) -and (Get-FileHash -LiteralPath $SeedModel -Algorithm SHA256).Hash -eq $expected) {
    Copy-Item -LiteralPath $SeedModel -Destination $model -Force
}
if (!(Test-Path -LiteralPath $model) -or (Get-FileHash -LiteralPath $model -Algorithm SHA256).Hash -ne $expected) {
    $partial = Join-Path $models '955717e8.th.partial'
    Download 'https://dl.fbaipublicfiles.com/demucs/hybrid_transformer/955717e8-8726e21a.th' $partial 'Downloading model (80 MiB)'
    if ((Get-FileHash -LiteralPath $partial -Algorithm SHA256).Hash -ne $expected) { throw 'Model checksum failed. Retry setup.' }
    Move-Item -LiteralPath $partial -Destination $model -Force
}
Report 'Verifying runtime and model'
& $python -c "import torch, demucs; print('Karaoke runtime ready. CUDA available:', torch.cuda.is_available())"
if ($LASTEXITCODE -ne 0) { throw 'Runtime validation failed.' }
if ($VerifyScript) {
    $verifyArgs = @('-I', $VerifyScript, $model)
    if ($Cuda) { $verifyArgs += '--gpu' }
    & $python @verifyArgs
    if ($LASTEXITCODE -ne 0) { throw 'Runtime or model verification failed. CPU setup remains unchanged.' }
}
Report 'Setup complete'
