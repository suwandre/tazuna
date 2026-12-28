; What tazuna adds to Tauri's Windows installer (tauri.conf.json bundle.windows.nsis.installerHooks).
;
; The installer ends tazuna-desktop.exe before it writes, and looks at no other program. The core the app carries (tazuna.exe)
; often runs on without the app: the phone host stays by design, a tool server or the last sync for a moment. Windows does not
; let a running program be overwritten, so the update stopped there with "Error opening file for writing", after the app itself
; was replaced and before the core, the uninstaller and the version were: a new app with an old core (the user, 2026-12-28).
;
; A running program can be renamed. The core moves aside, as `tazuna upgrade` does it (versions.rs), and what runs goes on
; undisturbed; a phone host makes way by itself once a later tazuna is there (phone/link.rs `make_way`).

; Those moved aside before; one that still runs stays until the next update.
!macro TAZUNA_FORGET_OLD
  Delete "$INSTDIR\tazuna.old*.exe"
  ClearErrors
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro TAZUNA_FORGET_OLD
  ${If} ${FileExists} "$INSTDIR\tazuna.exe"
    StrCpy $R7 1
    ${While} ${FileExists} "$INSTDIR\tazuna.old$R7.exe"
      IntOp $R7 $R7 + 1
    ${EndWhile}
    Rename "$INSTDIR\tazuna.exe" "$INSTDIR\tazuna.old$R7.exe"
    ; a copy in its place, which nothing runs: an install that is cancelled after this leaves the app with its core
    ${IfNot} ${Errors}
      CopyFiles /SILENT "$INSTDIR\tazuna.old$R7.exe" "$INSTDIR\tazuna.exe"
    ${EndIf}
    ClearErrors
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro TAZUNA_FORGET_OLD
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro TAZUNA_FORGET_OLD
!macroend
