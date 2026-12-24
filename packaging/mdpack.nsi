; MDZ Edit NSIS installer script (Unicode true). Build with: makensis packaging\mdpack.nsi
Unicode true
!include "MUI2.nsh"
!define APP_NAME "MDZ Edit"
!define APP_VERSION "0.1.0"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\MDZ Edit"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "..\dist\MDZ-Edit-0.1.0-setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\MDZ Edit"
RequestExecutionLevel user

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"

Section "MDZ Edit"
  SetOutPath "$INSTDIR"
  File "..\mdzedit.exe"
  File "..\README.md"
  File "..\LICENSE"
  File "..\THIRD_PARTY_NOTICES.md"
  File "..\DECISIONS.md"
  File "..\docs\架构说明.md"
  File "..\docs\验证报告.md"
  SetOutPath "$INSTDIR\samples"
  File "..\samples\项目方案.mdz"
  File "..\samples\banner.png"
  File "..\samples\legacy.md"
  File "..\samples\legacy-imported.mdz"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\MDZ Edit"
  CreateShortcut "$SMPROGRAMS\MDZ Edit\MDZ Edit.lnk" "$INSTDIR\mdzedit.exe"
  CreateShortcut "$DESKTOP\MDZ Edit.lnk" "$INSTDIR\mdzedit.exe"

  ; Register .mdz as an OpenWithProgid and default handler for the current user.
  WriteRegStr HKCU "Software\Classes\.mdz" "" "MDZEdit.Document"
  WriteRegStr HKCU "Software\Classes\.mdz" "Content Type" "application/x-mdzip"
  WriteRegStr HKCU "Software\Classes\.mdz\OpenWithProgids" "MDZEdit.Document" ""
  WriteRegStr HKCU "Software\Classes\MDZEdit.Document" "" "MDZ Edit 文档"
  WriteRegStr HKCU "Software\Classes\MDZEdit.Document\DefaultIcon" "" "$INSTDIR\mdzedit.exe,0"
  WriteRegStr HKCU "Software\Classes\MDZEdit.Document\shell\open\command" "" '"$INSTDIR\mdzedit.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\Applications\mdzedit.exe\SupportedTypes" ".mdz" ""

  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "MDZ Edit contributors"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\mdzedit.exe"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\MDZ Edit.lnk"
  Delete "$SMPROGRAMS\MDZ Edit\MDZ Edit.lnk"
  RMDir "$SMPROGRAMS\MDZ Edit"
  Delete "$INSTDIR\mdzedit.exe"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD_PARTY_NOTICES.md"
  Delete "$INSTDIR\DECISIONS.md"
  Delete "$INSTDIR\uninstall.exe"
  Delete "$INSTDIR\samples\*.*"
  RMDir "$INSTDIR\samples"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINST_KEY}"
  DeleteRegValue HKCU "Software\Classes\.mdz\OpenWithProgids" "MDZEdit.Document"
  DeleteRegKey HKCU "Software\Classes\MDZEdit.Document"
  DeleteRegKey HKCU "Software\Classes\.mdz"
  ; User documents and app data are intentionally preserved.
SectionEnd
