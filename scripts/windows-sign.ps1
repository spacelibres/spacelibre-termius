# Public release signing. Private keys stay with the selected certificate provider.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet('Check','Sign','Verify')][string]$Mode,
    [string[]]$Path,
    [string]$Thumbprint=$env:SPACELIBRE_SIGNING_THUMBPRINT,
    [string]$Publisher=$env:SPACELIBRE_SIGNING_SUBJECT
)
$ErrorActionPreference='Stop'
if (!$IsWindows) { throw 'Windows PowerShell 7 and the Windows SDK are required.' }
$tool=Get-ChildItem -Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" -File |
    Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1 -ExpandProperty FullName
if (!$tool) { throw 'Install the Windows SDK with SignTool.' }
if ($Thumbprint -and $Publisher) { throw 'Select only one Windows signing identity.' }
$provider=@()
if ($Thumbprint) {
    if ($Thumbprint -notmatch '^[a-fA-F0-9]{40}$') { throw 'Invalid signing certificate thumbprint.' }
    if ($Mode -ne 'Verify') {
        $cert=Get-Item -LiteralPath "Cert:\CurrentUser\My\$Thumbprint" -ErrorAction SilentlyContinue
        if (!$cert -or !$cert.HasPrivateKey -or $cert.Subject -eq $cert.Issuer -or
            $cert.NotBefore -gt (Get-Date) -or $cert.NotAfter -le (Get-Date) -or
            $cert.EnhancedKeyUsageList.ObjectId -notcontains '1.3.6.1.5.5.7.3.3' -or !$cert.Verify()) {
            throw 'A valid, trusted code-signing certificate with a private key is required.'
        }
        # /sha1 identifies a certificate in the store. The file digest is SHA-256.
        $provider=@('/s','My','/sha1',$Thumbprint)
    }
} elseif ($Publisher) {
    if ($Mode -ne 'Verify') {
        $dll=$env:SPACELIBRE_SIGNING_DLIB
        $metadata=$env:SPACELIBRE_SIGNING_METADATA
        if (!$dll -or !$metadata) { throw 'Missing Microsoft Artifact Signing client or metadata.' }
        $dll=(Get-Item -LiteralPath $dll).FullName
        $metadata=(Get-Item -LiteralPath $metadata).FullName
        $signature=Get-AuthenticodeSignature -LiteralPath $dll
        if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch '(^|, )O=Microsoft Corporation(,|$)') {
            throw 'Untrusted Microsoft Artifact Signing client.'
        }
        $provider=@('/dlib',$dll,'/dmdf',$metadata)
    }
} else {
    throw 'Windows signing identity required. See docs/windows-signing.md.'
}
if ($Mode -eq 'Check') { return }
if (!$Path) { throw 'Missing path to Windows executable.' }
foreach ($file in $Path) {
    $item=Get-Item -LiteralPath $file
    if ($item.PSIsContainer -or $item.Extension -ne '.exe') { throw 'Expected an executable.' }
    if ($Mode -eq 'Sign') {
        & $tool sign /fd SHA256 /tr http://timestamp.acs.microsoft.com /td SHA256 @provider $item.FullName
        if ($LASTEXITCODE -ne 0) { throw "Signing or timestamp failed for $($item.Name)." }
    }
    $sig=Get-AuthenticodeSignature -LiteralPath $item.FullName
    if ($sig.Status -ne 'Valid' -or $sig.SignatureType -ne 'Authenticode' -or
        !$sig.TimeStamperCertificate -or $sig.SignerCertificate.Subject -eq $sig.SignerCertificate.Issuer) {
        throw "Expected trusted timestamped Authenticode signature on $($item.Name). Status $($sig.Status)."
    }
    if (($Thumbprint -and $sig.SignerCertificate.Thumbprint -ne $Thumbprint) -or
        ($Publisher -and $sig.SignerCertificate.Subject -cne $Publisher)) {
        throw "Unexpected Windows publisher on $($item.Name)."
    }
    & $tool verify /pa /all /tw /q $item.FullName
    if ($LASTEXITCODE -ne 0) { throw "Windows signature verification failed for $($item.Name)." }
    Write-Output "Verified $($item.Name) — $($sig.SignerCertificate.Subject)"
}
