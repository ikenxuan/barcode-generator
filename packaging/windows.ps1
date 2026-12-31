#requires -Version 7.0
param(
    [string]$Binary = "$PSScriptRoot\..\target\release\bargen.exe",
    [string]$Compiler = "$env:ProgramFiles\Inno Setup 7\ISCC.exe"
)

$ErrorActionPreference = 'Stop'
if (!$PSBoundParameters.ContainsKey('Compiler') -and !(Test-Path -LiteralPath $Compiler)) {
    $Compiler = "$env:LOCALAPPDATA\Programs\Inno Setup 7\ISCC.exe"
}
if (!(Test-Path -LiteralPath $Compiler -PathType Leaf)) {
    throw 'Install Inno Setup 7 or specify -Compiler <path to ISCC.exe>.'
}

$executable = Get-Item -LiteralPath $Binary
$reader = [System.Reflection.PortableExecutable.PEReader]::new($executable.OpenRead())
try {
    $arch = switch ($reader.PEHeaders.CoffHeader.Machine) {
        'Amd64' { 'x64' }
        'Arm64' { 'arm64' }
        default { throw "Unsupported executable architecture: $_" }
    }
} finally {
    $reader.Dispose()
}

& $Compiler "--define=BargenBinary=$($executable.FullName)" "--define=Arch=$arch" "$PSScriptRoot\windows.iss"
if ($LASTEXITCODE) { throw "ISCC failed: $LASTEXITCODE" }
