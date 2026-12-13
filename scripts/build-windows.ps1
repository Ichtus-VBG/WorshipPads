# Builds Worship Pads for Windows on x64 and ARM64 and puts both exes in dist\.
#   -Toolchain msvc     (default) needs the Visual Studio Build Tools with the x64 and ARM64 C++ tools.
#   -Toolchain gnullvm  needs llvm-mingw (https://github.com/mstorsjo/llvm-mingw) on the PATH instead,
#                       which works without Visual Studio and without admin rights.
param(
    [ValidateSet('msvc', 'gnullvm')]
    [string] $Toolchain = 'msvc'
)
# Exit codes are checked explicitly: rustup and cargo write progress to stderr, which Windows PowerShell
# would otherwise treat as an error when the output is redirected.
$projectRoot = Split-Path $PSScriptRoot -Parent
Set-Location $projectRoot

# Executables contain source paths for error messages. Rewriting them keeps your user name and
# folder names out of the exe, so a locally built copy is safe to share.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$pathRemapping = "['--remap-path-prefix=$cargoHome=cargo', '--remap-path-prefix=$projectRoot=worship-pads']"

$exeNameByArchitecture = [ordered]@{
    'x86_64'  = 'WorshipPads-windows-x64.exe'
    'aarch64' = 'WorshipPads-windows-arm64.exe'
}

New-Item -ItemType Directory -Force 'dist' -ErrorAction Stop | Out-Null
foreach ($architecture in $exeNameByArchitecture.Keys) {
    $buildTarget = "$architecture-pc-windows-$Toolchain"
    rustup target add $buildTarget
    if ($LASTEXITCODE -ne 0) { throw "Could not install the Rust target $buildTarget" }
    cargo build --release --locked --target $buildTarget --config "target.$buildTarget.rustflags=$pathRemapping"
    if ($LASTEXITCODE -ne 0) { throw "Build for $buildTarget failed" }
    $exePath = Join-Path 'dist' $exeNameByArchitecture[$architecture]
    Copy-Item "target\$buildTarget\release\worship-pads.exe" $exePath -Force -ErrorAction Stop
}
Get-ChildItem 'dist\*.exe' | ForEach-Object { '{0}  {1:N1} MB' -f $_.Name, ($_.Length / 1MB) }
