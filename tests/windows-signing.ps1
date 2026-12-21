[CmdletBinding()]
param([Parameter(Mandatory)][string]$Unsigned)
$ErrorActionPreference='Stop'
$verify=Join-Path $PSScriptRoot '../scripts/windows-sign.ps1'
$sample=Get-ChildItem -Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" -File |
    Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1
$identity=(Get-AuthenticodeSignature -LiteralPath $sample.FullName).SignerCertificate
if ($identity.Subject -notmatch '(^|, )O=Microsoft Corporation(,|$)') { throw 'Expected a signed SDK sample' }
function Assert-RejectedSigningInput([scriptblock]$Operation,[string]$Expected) {
    try { & $Operation } catch {
        if ($_.Exception.Message -notlike "*$Expected*") { throw }
        return
    }
    throw "Expected rejection for $Expected"
}
# Exercise real Windows trust without adding test certificates or requiring private keys.
& $verify -Mode Verify -Path $sample.FullName -Thumbprint $identity.Thumbprint -Publisher ''
& $verify -Mode Verify -Path $sample.FullName -Publisher $identity.Subject -Thumbprint ''
Assert-RejectedSigningInput { & $verify -Mode Check -Thumbprint '' -Publisher '' } 'identity required'
Assert-RejectedSigningInput { & $verify -Mode Check -Thumbprint ('0'*40) -Publisher '' } 'private key'
Assert-RejectedSigningInput { & $verify -Mode Verify -Path $sample.FullName -Thumbprint ('0'*40) -Publisher '' } 'Unexpected Windows publisher'
Assert-RejectedSigningInput { & $verify -Mode Verify -Path $sample.FullName -Publisher 'CN=Wrong' -Thumbprint '' } 'Unexpected Windows publisher'
Assert-RejectedSigningInput { & $verify -Mode Verify -Path $Unsigned -Thumbprint $identity.Thumbprint -Publisher '' } 'NotSigned'
Write-Output 'Windows publisher validation passed.'
