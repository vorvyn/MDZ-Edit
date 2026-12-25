; Built by packaging/build-release.ps1 using the same x64 executable as the ZIP.
Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "Sections.nsh"
!include "FileFunc.nsh"
!include "x64.nsh"
!include "WinVer.nsh"

!define APP "MDZ Edit"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\MDZ Edit"
Name "${APP} ${APP_VERSION}"
OutFile "${SETUP_PATH}"
InstallDir "$LOCALAPPDATA\Programs\MDZ Edit"
BrandingText "${APP}  ${APP_VERSION}  ·  Windows x64"
VIProductVersion "${VERSION_CORE}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"
VIAddVersionKey "FileDescription" "MDZ Edit Setup (Windows x64)"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 MDZ Edit contributors"

Var PreviousDir
Var Options
Var Registration

!define MUI_ICON "${APP_ICON}"
!define MUI_UNICON "${APP_ICON}"
!define MUI_ABORTWARNING
!define MUI_COMPONENTSPAGE_TEXT_TOP "$(OptionsHint)"
!define MUI_COMPONENTSPAGE_NODESC
!insertmacro MUI_PAGE_LICENSE "${LICENSE_PAGE}"
!insertmacro MUI_PAGE_COMPONENTS
!define MUI_PAGE_CUSTOMFUNCTION_PRE DirectoryPre
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\mdzedit.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"

LangString OptionsHint ${LANG_SIMPCHINESE} "选择要添加到「打开方式」的文件类型。默认程序可在 Windows 设置中另行指定。"
LangString OptionsHint ${LANG_ENGLISH} "Choose file types to add to Open with. You can choose the default app in Windows Settings."
LangString MdzFile ${LANG_SIMPCHINESE} ".mdz    MDZ 单文件文档"
LangString MdzFile ${LANG_ENGLISH} ".mdz    MDZ documents"
LangString MdFile ${LANG_SIMPCHINESE} ".md      Markdown 文档"
LangString MdFile ${LANG_ENGLISH} ".md      Markdown documents"
LangString TxtFile ${LANG_SIMPCHINESE} ".txt       纯文本文件"
LangString TxtFile ${LANG_ENGLISH} ".txt       Plain text files"
LangString DesktopLink ${LANG_SIMPCHINESE} "创建桌面快捷方式"
LangString DesktopLink ${LANG_ENGLISH} "Create a desktop shortcut"
LangString NeedWindows ${LANG_SIMPCHINESE} "MDZ Edit 需要 Windows 10 或更高版本的 64 位系统。"
LangString NeedWindows ${LANG_ENGLISH} "MDZ Edit requires 64-bit Windows 10 or later."
LangString NeedEmpty ${LANG_SIMPCHINESE} "请为 MDZ Edit 选择空文件夹，避免覆盖已有文件。"
LangString NeedEmpty ${LANG_ENGLISH} "Choose an empty folder for MDZ Edit to protect your existing files."
LangString CloseApp ${LANG_SIMPCHINESE} "请关闭 MDZ Edit 后重试。"
LangString CloseApp ${LANG_ENGLISH} "Close MDZ Edit and try again."
LangString RegisterError ${LANG_SIMPCHINESE} "文件关联未能更新。请在编辑器的「文件 → 文件关联」中重试。"
LangString RegisterError ${LANG_ENGLISH} "Could not update file associations. Try again in the editor's File menu."

; These sections are independent. Registration is applied once, after copying the EXE.
Section "$(MdzFile)" SecMdz
SectionEnd
Section /o "$(MdFile)" SecMd
SectionEnd
Section /o "$(TxtFile)" SecTxt
SectionEnd
Section /o "$(DesktopLink)" SecDesktop
SectionEnd

!macro FileOption id ext prog
  ; On upgrades, retain the actual per-copy settings, including changes made in the editor.
  ${If} $PreviousDir != ""
    ReadRegStr $0 HKCU "Software\Classes\${prog}\shell\open\command" ""
    ${If} $0 == '"$PreviousDir\mdzedit.exe" "%1"'
      !insertmacro SelectSection ${id}
    ${Else}
      !insertmacro UnselectSection ${id}
    ${EndIf}
  ${EndIf}
  ClearErrors
  ${GetOptions} "$Options" "/${ext}=" $0
  ${IfNot} ${Errors}
    ${If} $0 == "1"
      !insertmacro SelectSection ${id}
    ${ElseIf} $0 == "0"
      !insertmacro UnselectSection ${id}
    ${EndIf}
  ${EndIf}
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP|MB_OK "$(NeedWindows)" /SD IDOK
    Abort
  ${EndIf}
  SetRegView 64
  ReadRegStr $PreviousDir HKCU "${UNINSTALL_KEY}" "InstallLocation"
  ${If} $PreviousDir != ""
    StrCpy $INSTDIR "$PreviousDir"
    ReadRegDWORD $0 HKCU "${UNINSTALL_KEY}" "DesktopShortcut"
    ${If} $0 == 1
      !insertmacro SelectSection ${SecDesktop}
    ${EndIf}
  ${EndIf}
  ${GetParameters} $Options
  !insertmacro FileOption ${SecMdz} MDZ MDZEdit.Document
  !insertmacro FileOption ${SecMd} MD MDZEdit.Markdown
  !insertmacro FileOption ${SecTxt} TXT MDZEdit.Text
FunctionEnd

Function DirectoryPre
  ${If} $PreviousDir != ""
    Abort
  ${EndIf}
FunctionEnd

!macro CheckNotRunning
  ${If} ${FileExists} "$INSTDIR\mdzedit.exe"
  retry_open:
    ClearErrors
    FileOpen $0 "$INSTDIR\mdzedit.exe" a
    ${If} ${Errors}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(CloseApp)" /SD IDCANCEL IDRETRY retry_open
      Abort
    ${EndIf}
    FileClose $0
  ${EndIf}
!macroend

!macro SetType id ext
  ${If} ${SectionIsSelected} ${id}
    StrCpy $Registration "$Registration --register-${ext}"
  ${Else}
    StrCpy $Registration "$Registration --unregister-${ext}"
  ${EndIf}
!macroend

; Do not replace examples on upgrade. Only remove our own, unedited files.
!macro InstallSample file
  ${IfNot} ${FileExists} "$INSTDIR\samples\${file}"
    File "..\samples\${file}"
    GetFileTime "$INSTDIR\samples\${file}" $0 $1
    WriteRegStr HKCU "${UNINSTALL_KEY}" "sample:${file}" "$0:$1"
  ${EndIf}
!macroend
!macro RemoveSample file
  ReadRegStr $2 HKCU "${UNINSTALL_KEY}" "sample:${file}"
  GetFileTime "$INSTDIR\samples\${file}" $0 $1
  ${If} $2 == "$0:$1"
    Delete "$INSTDIR\samples\${file}"
  ${EndIf}
!macroend
!macro Samples action
  !insertmacro ${action} "湖畔手记.mdz"
  !insertmacro ${action} "Lake-Journal.mdz"
  !insertmacro ${action} "项目方案.mdz"
  !insertmacro ${action} "banner.png"
  !insertmacro ${action} "legacy.md"
  !insertmacro ${action} "legacy-imported.mdz"
!macroend

Section "-Install"
  ${If} $PreviousDir == ""
  ${AndIf} ${FileExists} "$INSTDIR\*.*"
    System::Call 'shlwapi::PathIsDirectoryEmptyW(w "$INSTDIR") i.r0'
    ${If} $0 == 0
      MessageBox MB_ICONSTOP|MB_OK "$(NeedEmpty)" /SD IDOK
      Abort
    ${EndIf}
  ${EndIf}
  !insertmacro CheckNotRunning
  SetOutPath "$INSTDIR"
  File /oname=mdzedit.exe "${APP_EXE}"
  File "..\LICENSE"
  File "..\THIRD_PARTY_NOTICES.md"
  File "..\README.md"
  File "..\README.en.md"
  File "..\DECISIONS.md"
  SetOutPath "$INSTDIR\docs"
  File "..\docs\架构说明.md"
  File "..\docs\验证报告.md"
  File "..\docs\开发任务.md"
  SetOutPath "$INSTDIR\docs\screenshots"
  File "..\docs\screenshots\??-*.png"
  SetOutPath "$INSTDIR\docs\screenshots\en"
  File "..\docs\screenshots\en\??-*.png"
  SetOutPath "$INSTDIR\samples"
  !insertmacro Samples InstallSample
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "MDZ Edit contributors"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\mdzedit.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1

  CreateDirectory "$SMPROGRAMS\MDZ Edit"
  CreateShortcut "$SMPROGRAMS\MDZ Edit\MDZ Edit.lnk" "$INSTDIR\mdzedit.exe"
  ${If} ${SectionIsSelected} ${SecDesktop}
    CreateShortcut "$DESKTOP\MDZ Edit.lnk" "$INSTDIR\mdzedit.exe"
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "DesktopShortcut" 1
  ${Else}
    ReadRegDWORD $0 HKCU "${UNINSTALL_KEY}" "DesktopShortcut"
    ${If} $0 == 1
      Delete "$DESKTOP\MDZ Edit.lnk"
    ${EndIf}
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "DesktopShortcut" 0
  ${EndIf}

  StrCpy $Registration ""
  !insertmacro SetType ${SecMdz} mdz
  !insertmacro SetType ${SecMd} md
  !insertmacro SetType ${SecTxt} txt
  ClearErrors
  ExecWait '"$INSTDIR\mdzedit.exe"$Registration' $0
  ${If} ${Errors}
  ${OrIf} $0 != 0
    MessageBox MB_ICONEXCLAMATION|MB_OK "$(RegisterError)" /SD IDOK
    SetErrorLevel 2
  ${EndIf}
SectionEnd

; Uninstall only our named screenshots, preserving any files the user added.
!macro RemoveScreenshot name
  Delete "$INSTDIR\docs\screenshots\${name}.png"
  Delete "$INSTDIR\docs\screenshots\en\${name}.png"
!macroend

Section "Uninstall"
  SetRegView 64
  ReadRegStr $0 HKCU "${UNINSTALL_KEY}" "InstallLocation"
  ${If} $0 != "$INSTDIR"
    Abort
  ${EndIf}
  !insertmacro CheckNotRunning
  ${If} ${FileExists} "$INSTDIR\mdzedit.exe"
    ClearErrors
    ExecWait '"$INSTDIR\mdzedit.exe" --unregister-mdz --unregister-md --unregister-txt' $0
    ${If} ${Errors}
    ${OrIf} $0 != 0
      MessageBox MB_ICONEXCLAMATION|MB_OK "$(RegisterError)" /SD IDOK
      Abort
    ${EndIf}
  ${EndIf}
  ReadRegDWORD $0 HKCU "${UNINSTALL_KEY}" "DesktopShortcut"
  ${If} $0 == 1
    Delete "$DESKTOP\MDZ Edit.lnk"
  ${EndIf}
  Delete "$SMPROGRAMS\MDZ Edit\MDZ Edit.lnk"
  RMDir "$SMPROGRAMS\MDZ Edit"
  !insertmacro Samples RemoveSample
  RMDir "$INSTDIR\samples"
  Delete "$INSTDIR\docs\架构说明.md"
  Delete "$INSTDIR\docs\验证报告.md"
  Delete "$INSTDIR\docs\开发任务.md"
  !insertmacro RemoveScreenshot 00-welcome
  !insertmacro RemoveScreenshot 01-home
  !insertmacro RemoveScreenshot 02-sample
  !insertmacro RemoveScreenshot 03-imported
  !insertmacro RemoveScreenshot 04-find
  !insertmacro RemoveScreenshot 05-source
  !insertmacro RemoveScreenshot 06-dark
  !insertmacro RemoveScreenshot 07-close-dialog
  !insertmacro RemoveScreenshot 08-plain-md
  !insertmacro RemoveScreenshot 09-file-menu
  !insertmacro RemoveScreenshot 10-association
  !insertmacro RemoveScreenshot 11-about
  !insertmacro RemoveScreenshot 12-language
  !insertmacro RemoveScreenshot 14-updates
  Delete "$INSTDIR\docs\screenshots\13-icons.png"
  RMDir "$INSTDIR\docs\screenshots\en"
  RMDir "$INSTDIR\docs\screenshots"
  RMDir "$INSTDIR\docs"
  Delete "$INSTDIR\mdzedit.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD_PARTY_NOTICES.md"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\README.en.md"
  Delete "$INSTDIR\DECISIONS.md"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
