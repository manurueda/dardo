<#
.SYNOPSIS
  Build dardo.exe for Windows x64, and put the files for its voice beside it.

.DESCRIPTION
  dardo.exe is one file that needs nothing else: a clean Windows has no Visual C++
  runtime, so the C runtime is linked in. And a program tells where its source was, in a
  folder with the name of a user, so those places get neutral names.
  What runs the speech models, ONNX Runtime, is built for the DLLs of that runtime and
  does not link with the one inside. So it becomes a DLL, made of the library that
  Dardo has inside anywhere else, and the DLLs that it needs lie beside it. Dardo loads
  it when somebody talks: without those files it cannot hear, and all else works.
  All of that is checked.

.EXAMPLE
  pwsh windows/packaging/build-program.ps1 -To C:\somewhere\dardo.exe
#>
param(
  [Parameter(Mandatory = $true)] [string] $To
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$Root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..\..")).Path
$Target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Root "target" }
$CargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME ".cargo" }
$Folder = Split-Path -Parent $To
$Engine = Join-Path $Folder "onnxruntime.dll"

$Previous = @($env:CARGO_ENCODED_RUSTFLAGS, $env:CC_SHELL_ESCAPED_FLAGS, $env:CFLAGS_x86_64_pc_windows_msvc)
$Manifest = Join-Path $Root "Cargo.toml"
$Neutral = "--remap-path-prefix=$Root=dardo", "--remap-path-prefix=$CargoHome=cargo"
try {
  # This way a path may have spaces.
  $env:CARGO_ENCODED_RUSTFLAGS = (@("-Ctarget-feature=+crt-static") + $Neutral) -join [char]0x1f
  # The same for the parts that are written in C.
  $env:CC_SHELL_ESCAPED_FLAGS = "1"
  $env:CFLAGS_x86_64_pc_windows_msvc = "'/d1trimfile:$CargoHome\'"
  cargo build --locked --release --manifest-path $Manifest -p dardo-windows --features speech-beside --bin dardo-windows
  if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
  # In a folder of its own: with other flags each build would throw the other away.
  # DirectML is for the graphics card, which Dardo leaves alone. So nothing loads it before
  # somebody calls it, and it does not matter which one a Windows has.
  $env:CARGO_ENCODED_RUSTFLAGS = $Neutral -join [char]0x1f
  cargo rustc --locked --release --manifest-path $Manifest --target-dir (Join-Path $Target "engine") `
    -p ort-sys --lib --crate-type cdylib -- `
    "-Clink-arg=/EXPORT:OrtGetApiBase" "-Clink-arg=/DELAYLOAD:DirectML.dll" "-Clink-arg=delayimp.lib"
  if ($LASTEXITCODE -ne 0) { throw "cargo rustc failed" }
} finally {
  $env:CARGO_ENCODED_RUSTFLAGS, $env:CC_SHELL_ESCAPED_FLAGS, $env:CFLAGS_x86_64_pc_windows_msvc = $Previous
}
Copy-Item -LiteralPath (Join-Path $Target "release\dardo-windows.exe") -Destination $To
Copy-Item -LiteralPath (Join-Path $Target "engine\release\ort_sys.dll") -Destination $Engine
# Whose they are, THIRD-PARTY-NOTICES.txt says: notices/ has it.
$Runtime = "msvcp140.dll", "msvcp140_1.dll", "vcruntime140.dll", "vcruntime140_1.dll"
$VisualStudio = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -property installationPath
$From = (Get-Item "$VisualStudio\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT" | Select-Object -Last 1).FullName
$Runtime | ForEach-Object { Copy-Item -LiteralPath (Join-Path $From $_) -Destination $Folder }
$Files = @($To, $Engine) + @($Runtime | ForEach-Object { Join-Path $Folder $_ })

# A program names the DLLs it imports. A machine that builds has the runtime,
# so to start the program here would not tell.
if (Select-String -LiteralPath $To -SimpleMatch -Pattern $Runtime -List) {
  throw "the program needs a Visual C++ runtime DLL, which a clean Windows does not have"
}
$DumpBin = (Get-Item "$VisualStudio\VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe" | Select-Object -Last 1).FullName
foreach ($File in $Files) {
  $Said = & $DumpBin /nologo /dependents $File
  if ($LASTEXITCODE -ne 0) { throw "dumpbin does not say what $File imports" }
  foreach ($Dll in ($Said | Where-Object { $_ -match '^\s+\S+\.dll$' } | ForEach-Object { $_.Trim() })) {
    if ($Dll -like "api-ms-win-*" -or (Test-Path -LiteralPath (Join-Path $Folder $Dll))) { continue }
    # Each DLL of Windows is signed as a part of it, and not only by Microsoft.
    $Known = Join-Path $env:SystemRoot "System32\$Dll"
    if ((Test-Path -LiteralPath $Known) -and (Get-AuthenticodeSignature -LiteralPath $Known).IsOSBinary) { continue }
    throw "$File needs $Dll, which a clean Windows does not have"
  }
}
$Paths = @($Root, $CargoHome) | ForEach-Object { $_; $_.Replace('\', '/') }
if (Select-String -LiteralPath $Files -SimpleMatch -Pattern $Paths -List) {
  throw "the program holds paths of this machine"
}
# Since 1.31 the engine for speech tells Microsoft what it does on each computer, when
# Microsoft builds it. This one does not, and the README promises that.
# https://github.com/microsoft/onnxruntime/blob/v1.31.0/docs/Privacy.md
if (Select-String -LiteralPath $Files -SimpleMatch -Pattern "data.microsoft.com" -List) {
  throw "an address for statistics of Microsoft is in the program"
}
