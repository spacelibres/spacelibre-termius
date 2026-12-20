# Check the actual PE imports, even on development machines with the VC runtime installed.
[CmdletBinding()]
param([Parameter(Mandatory)][string[]]$Path)
$ErrorActionPreference = 'Stop'
$tool = Get-Command dumpbin.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source
if (!$tool) {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
    $tool = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' | Select-Object -First 1
}
if (!$tool) { throw 'Install Visual Studio C++ Build Tools to check Windows runtime dependencies.' }

foreach ($file in $Path) {
    $exe = Get-Item -LiteralPath $file
    $report = & $tool /nologo /dependents $exe.FullName
    if ($LASTEXITCODE -ne 0) { throw "dumpbin failed for $file" }
    $imports = @($report | ForEach-Object { $_.Trim() } | Where-Object { $_ -match '^[^\s]+\.dll$' })
    if ($imports -notcontains 'kernel32.dll') { throw "Could not verify the PE imports in $file" }
    $runtime = $imports | Where-Object { $_ -match '^(vcruntime|msvcp|msvcr|concrt|vcomp|vccorlib|vcamp|mfc)\d.*\.dll$' }
    if ($runtime) { throw "$file requires the VC++ runtime ($($runtime -join ', ')). Rebuild using .cargo/config.toml without overriding rustflags." }
    Write-Output "$($exe.Name) passes the VC++ runtime dependency check."
}
