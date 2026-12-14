; Syndocal 3D is installed beside the main application.
Var SyndocalViewerInstalled

; A running viewer locks its file. It can hold an unsaved 3D layout, so ask in
; every visible mode, including the updater's passive mode.
!macro SYNDOCAL_CLOSE_VIEWER
  nsis_tauri_utils::FindProcessCurrentUser "syndocal-3d.exe"
  Pop $R0
  ${If} $R0 = 0
    ${IfNot} ${Silent}
      MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "Syndocal 3D is running. Save the 3D layout, then press OK to close it.$\r$\nSyndocal 3Dが起動中です。3D配置を保存してからOKを押すと、Syndocal 3Dを閉じて続けます。" IDOK +2
      Abort
    ${EndIf}
    nsis_tauri_utils::FindProcessCurrentUser "syndocal-3d.exe"
    Pop $R0
    ${If} $R0 = 0
      nsis_tauri_utils::KillProcessCurrentUser "syndocal-3d.exe"
      Pop $R0
      Sleep 500
      ${If} $R0 <> 0
        MessageBox MB_ICONSTOP|MB_OK "Syndocal 3D could not be closed. Close it and run Setup again." /SD IDOK
        SetErrorLevel 1
        Abort
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

!macro SYNDOCAL_CREATE_VIEWER_SHORTCUT LINK
  CreateShortcut "${LINK}" "$INSTDIR\syndocal-3d.exe"
!macroend

!macro SYNDOCAL_REMOVE_VIEWER_SHORTCUT LINK
  !insertmacro IsShortcutTarget "${LINK}" "$INSTDIR\syndocal-3d.exe"
  Pop $0
  ${If} $0 = 1
    !insertmacro UnpinShortcut "${LINK}"
    Delete "${LINK}"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro SYNDOCAL_CLOSE_VIEWER
!macroend
