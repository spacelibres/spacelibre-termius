# Windows downloads and publisher signing

**English** · [简体中文](windows-signing.zh-CN.md) · [Wiki](https://github.com/spacelibres/spacelibre-termius/wiki) · [Downloads](https://github.com/spacelibres/spacelibre-termius/releases/latest)

## Tray and sign-in

The optional sign-in command uses the current user's Windows Run entry named `spacelibre SSH`, pointing to the registered, default per-user desktop with `--background`. The tray never registers a cached version or the web gateway. Turn it off before uninstalling an old installer. The v0.0.58 uninstaller requests a normal quit and removes only its matching sign-in entry. If exit is refused or takes over five seconds, finish active work, quit and retry. The isolated smoke test uses `SPACELIBRE_EXIT_ON_CLOSE=1` to shut down without a tray.

## First launch after interactive setup

Only the interactive Windows installer uses the internal arguments `--prepare-install`, `--wait-install` and `--finish-install`, each with the setup window handle. The first starts the hidden installed executable and loads packaged assets in WebView2. This can create the local web profile. The second waits on a Windows event for the first renderer request, for at most 15 seconds. No active preparation means no wait. Finish with Run checked signals the same process or starts normally if it is gone. Only then can the application access the vault or start update checks. With Run unchecked, the hidden process exits after the installer closes and a two-second grace period. Silent setup skips preparation.

For regression testing run `cargo test --locked --test install_start -- --ignored` on Windows with WebView2. For interactive timing use a fresh profile and isolated installation. Record setup time separately from Finish to visible window and visible workspace. Check that the window PID stays the same and the vault lock is absent before Finish. Repeat with Run unchecked and with silent setup.

## First download

On the [latest release](https://github.com/spacelibres/spacelibre-termius/releases/latest) choose the x64 setup EXE for a Start menu installation or the portable ZIP for a folder you manage yourself. Both contain the desktop and gateway. From v0.0.36 the release notes show the SHA-256 for both files. In PowerShell, substitute your downloaded filename.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\spacelibre-ssh-0.0.36-windows-x64-setup.exe
```

Stop if the checksum differs. Windows builds currently lack a trusted Authenticode signature, including the legacy v0.0.29 helper. If SmartScreen displays **Unknown publisher**, choose **Don't run**. Leave SmartScreen enabled. On managed devices that require a trusted signature, wait for a publisher-signed release.

A checksum checks file contents. Authenticode identifies the Windows publisher. The updater uses a separate Ed25519 public key to verify its manifest. Existing users on v0.0.29 or later can open **Settings → Software updates** without the helper. See [Microsoft's SmartScreen guidance](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation). Even a signed file may need to build reputation. A self-signed certificate does not establish public trust.

## Maintainer prerequisites

Use Windows x64, PowerShell 7, NSIS 3 and the [Windows SDK SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool). Choose one signing identity. Keep private keys on the hardware token or signing service. Never upload private keys to this repository, chat or build artifacts.

### Publicly trusted code-signing certificate

Complete the certificate authority's identity verification, install the key provider and confirm that the current Windows user can access the signing key. A website TLS certificate is unsuitable. Select the exact certificate by thumbprint.

```powershell
Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert |
    Select-Object Subject, Thumbprint, HasPrivateKey, NotAfter
$env:SPACELIBRE_SIGNING_THUMBPRINT = '<certificate thumbprint>'
```

### Microsoft Artifact Signing

Review [eligibility and region requirements](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart). Follow the [integration guide](https://learn.microsoft.com/en-us/azure/artifact-signing/how-to-signing-integrations) for a verified Public Trust profile, signing permission, client and JSON metadata. Use the full subject to verify identity across short-lived certificate rotations.

```powershell
$env:SPACELIBRE_SIGNING_DLIB = '<absolute path to x64 Azure.CodeSigning.Dlib.dll>'
$env:SPACELIBRE_SIGNING_METADATA = '<absolute path to metadata.json>'
$env:SPACELIBRE_SIGNING_SUBJECT = '<expected full certificate subject>'
```

## Building a publisher-signed installer

```powershell
$ErrorActionPreference = 'Stop'
./scripts/windows-sign.ps1 -Mode Check
./scripts/verify.ps1 -Release
./scripts/installer.ps1 -Compiler 'makensis.exe' -Sign
```

1. Packaging prepares version-matched guides in `output/manual`. Local links remain usable together and other source links point to the release tag. Ordinary CI puts unsigned files in `output/unsigned`. The separate `npm run publish:update` workflow selects the verified tag's setup and portable ZIP in `windows-unsigned` mode. Release notes disclose the status. This mode excludes the standalone migration helper.
2. The `-Sign` option signs copies of the desktop, gateway and uninstaller in a temporary directory, then creates and signs the installer. SHA-256, RFC 3161 timestamp, Windows trust and publisher matching are required. Failure stops the workflow. The smoke test compares all three extracted executables with signed samples, starts them and uninstalls.
3. After verification the installer, portable ZIP and migration helper in `output` are ready for the signed release process. The helper is byte-identical to the signed desktop. Use the embedded product version.
4. Add the matching Linux and macOS packages. Run `node scripts/build-updates.mjs` without options to recheck publisher signatures and bind Windows artifacts to the Ed25519 manifest. Follow the [update guide](updates.md). Validate the publisher and timestamp on a clean machine without internal roots before publishing.
