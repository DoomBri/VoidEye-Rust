param(
    [Parameter(Mandatory=$true)][string]$Exe,
    [string]$OutputDirectory='release'
)

$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$exePath=(Resolve-Path -LiteralPath $Exe).Path
$output=[IO.Path]::GetFullPath($OutputDirectory)
[IO.Directory]::CreateDirectory($output) | Out-Null
$archive=Join-Path $output 'Void.Eye.Rust_files.zip'
$checksum=Join-Path $output 'SHA256SUMS.txt'
if ((Test-Path -LiteralPath $archive) -or (Test-Path -LiteralPath $checksum)) {
    throw 'Release files already exist. Choose a fresh output directory.'
}
$files=[ordered]@{
    'VoidEye.exe'=$exePath
    'Install Wallpaper.bat'=(Join-Path $root 'Install Wallpaper.bat')
    'Disable Autostart.bat'=(Join-Path $root 'Disable Autostart.bat')
    'Run Wallpaper.bat'=(Join-Path $root 'Run Wallpaper.bat')
    'Run Window.bat'=(Join-Path $root 'Run Window.bat')
    'README.md'=(Join-Path $root 'README.md')
    'Preview.webp'=(Join-Path $root 'Preview.webp')
}
foreach($file in $files.Values) {
    if(-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Missing release file: $file" }
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip=[IO.Compression.ZipFile]::Open($archive,[IO.Compression.ZipArchiveMode]::Create)
try {
    foreach($name in $files.Keys) {
        [IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
            $zip,$files[$name],$name,[IO.Compression.CompressionLevel]::Optimal) | Out-Null
    }
} finally { $zip.Dispose() }
$hash=(Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  Void.Eye.Rust_files.zip" | Set-Content -LiteralPath $checksum -Encoding ASCII
Get-Item -LiteralPath $archive,$checksum
