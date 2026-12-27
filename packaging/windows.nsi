Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "FileFunc.nsh"
!define APP "spacelibre SSH"
!define BIN "spacelibre-termius.exe"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\spacelibreSSH"
Name "${APP}"
OutFile "${OUTPATH}"
InstallDir "$LOCALAPPDATA\Programs\spacelibre SSH"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${APP} Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "spacelibre"
!define MUI_ICON "..\dist\app.ico"
!define MUI_UNICON "..\dist\app.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${BIN}"
!define MUI_FINISHPAGE_RUN_PARAMETERS "--finish-install $HWNDPARENT"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!ifdef EXPORT_UNINSTALLER
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!endif
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "TradChinese"
!insertmacro MUI_LANGUAGE "Japanese"
!insertmacro MUI_LANGUAGE "Korean"
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "Portuguese"
!insertmacro MUI_LANGUAGE "French"
!insertmacro MUI_LANGUAGE "German"
!insertmacro MUI_LANGUAGE "Italian"
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "Arabic"
!insertmacro MUI_LANGUAGE "Hindi"
!insertmacro MUI_LANGUAGE "Indonesian"
!insertmacro MUI_LANGUAGE "Vietnamese"
!insertmacro MUI_LANGUAGE "Thai"
!insertmacro MUI_LANGUAGE "Turkish"
!insertmacro MUI_LANGUAGE "Dutch"
!insertmacro MUI_LANGUAGE "Polish"
!insertmacro MUI_LANGUAGE "Farsi"
!insertmacro MUI_LANGUAGE "Ukrainian"
!insertmacro MUI_LANGUAGE "Hebrew"
!insertmacro MUI_LANGUAGE "Swedish"
Section
!ifdef EXPORT_UNINSTALLER
  WriteUninstaller "$EXEDIR\Uninstall.exe"
!else
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "${BINPATH}"
  ; Only interactive setup prepares the local renderer. Rust waits for Run.
  IfSilent +2
  Exec '"$INSTDIR\${BIN}" --prepare-install $HWNDPARENT'
  File "${GATEWAYPATH}"
  File "..\output\manual\web.md"
  File "..\output\manual\README.md"
  File "..\output\manual\CHANGELOG.md"
  File "..\output\manual\features.md"
  File "..\output\THIRD-PARTY-NOTICES.txt"
  File "${UNINSTPATH}"
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/ISOLATED" $1
  IfErrors register done
  register:
    CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\${BIN}"
    CreateShortcut "$SMPROGRAMS\spacelibre SSH Web.lnk" "$INSTDIR\spacelibre-gateway.exe"
    WriteRegStr HKCU "${KEY}" "DisplayName" "${APP}"
    WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\${BIN}"
    WriteRegStr HKCU "${KEY}" "Publisher" "spacelibre"
    WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "${KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  done:
    IfSilent +2
    ExecWait '"$INSTDIR\${BIN}" --wait-install $HWNDPARENT'
!endif
SectionEnd

!ifdef EXPORT_UNINSTALLER
Section "Uninstall"
  SetShellVarContext current
  ReadRegStr $0 HKCU "${KEY}" "InstallLocation"
  StrCmp $0 $INSTDIR 0 files
    IfFileExists "$INSTDIR\${BIN}" 0 unregister
    ClearErrors
    ExecWait '"$INSTDIR\${BIN}" --quit' $1
    IfErrors stop
    StrCmp $1 0 unregister
  stop:
    Abort
  unregister:
    ReadRegStr $1 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${APP}"
    StrCmp $1 '"$INSTDIR\${BIN}" --background' 0 +2
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${APP}"
    Delete "$SMPROGRAMS\${APP}.lnk"
    Delete "$SMPROGRAMS\spacelibre SSH Web.lnk"
    DeleteRegKey HKCU "${KEY}"
  files:
    Delete "$INSTDIR\${BIN}"
    Delete "$INSTDIR\spacelibre-gateway.exe"
    Delete "$INSTDIR\web.md"
    Delete "$INSTDIR\README.md"
    Delete "$INSTDIR\CHANGELOG.md"
    Delete "$INSTDIR\features.md"
    Delete "$INSTDIR\THIRD-PARTY-NOTICES.txt"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
SectionEnd
!endif
