; The dock (orange.exe) is a bundled sidecar, not the Tauri main binary, so the
; installer stops and starts it itself.
!include "${__FILEDIR__}\taskbar.nsh"
!define ORANGE_INSTALLER_DIRECTORY "${__FILEDIR__}"
!include "${__FILEDIR__}\privacy-preferences.nsh"

; Quits the dock, gives the Windows taskbar back and waits for every
; orange.exe (dock and watchdog) to exit, so its file can be replaced.
!macro ORANGE_STOP_DOCK
  ${If} ${FileExists} "$INSTDIR\orange.exe"
    ExecWait '"$INSTDIR\orange.exe" --quit'
  ${EndIf}
  StrCpy $ORANGEDockStopped 0
  StrCpy $R8 0
  ${Do}
    nsis_tauri_utils::FindProcessCurrentUser "orange.exe"
    Pop $R9
    ${If} $R9 <> 0
      StrCpy $ORANGEDockStopped 1
      ${Break}
    ${EndIf}
    ${If} $R8 >= 50
      ; Still running after 5 s: force it, then verify it really stopped.
      nsis_tauri_utils::KillProcessCurrentUser "orange.exe"
      Pop $R9
      Sleep 300
      nsis_tauri_utils::FindProcessCurrentUser "orange.exe"
      Pop $R9
      ${If} $R9 <> 0
        StrCpy $ORANGEDockStopped 1
      ${EndIf}
      ${Break}
    ${EndIf}
    Sleep 100
    IntOp $R8 $R8 + 1
  ${Loop}
  StrCpy $ORANGETaskbarRestored 0
  ${If} $ORANGEDockStopped = 1
    !insertmacro ORANGE_RESTORE_TASKBAR
  ${EndIf}
  !insertmacro ORANGE_FREE_HOOK
  !insertmacro ORANGE_STOP_SETTINGS
!macroend

; Settings (orange-settings.exe, the main binary) may still be running: the
; window an update was started from, or a background update the dock began.
; Only the dock, its helpers or Settings itself start it, and they are gone
; by now, so once stopped it stays stopped. Left to the template's Restart
; Manager check instead, a copy it could not end aborted the install with
; "Failed to kill ORANGE" (issue #286).
!macro ORANGE_STOP_SETTINGS
  StrCpy $R8 0
  ${Do}
    nsis_tauri_utils::FindProcessCurrentUser "orange-settings.exe"
    Pop $R9
    ${If} $R9 <> 0
    ${OrIf} $R8 >= 30
      ${Break}
    ${EndIf}
    nsis_tauri_utils::KillProcessCurrentUser "orange-settings.exe"
    Pop $R9
    Sleep 100
    IntOp $R8 $R8 + 1
  ${Loop}
!macroend

; The genie's hook DLL is loaded into other programs while the dock runs.
; They let go of it once the dock has quit and they handle a message, which
; it prompts, but an idle one may still hold it. A file in use can be renamed,
; though not replaced or deleted: move it aside, so the new copy can be
; written, and delete it (and any left from earlier runs) where possible.
!macro ORANGE_FREE_HOOK
  Push $9
  Delete "$INSTDIR\orange_hook.*.old"
  ${If} ${FileExists} "$INSTDIR\orange_hook.dll"
    System::Call 'kernel32::GetTickCount() i.r9'
    Rename "$INSTDIR\orange_hook.dll" "$INSTDIR\orange_hook.$9.old"
    Delete "$INSTDIR\orange_hook.$9.old"
  ${EndIf}
  ClearErrors
  Pop $9
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro ORANGE_STOP_DOCK
  ${If} $ORANGEDockStopped <> 1
    SetErrorLevel 2
    Abort "ORANGE is still running. Installation stopped before replacing app files. Close ORANGE and try again."
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $ORANGEPrivacyOffline = 1
    Push "$APPDATA\ORANGE"
    Call ORANGEApplyPrivacyPreferences
    ${If} ${Errors}
      Abort "Could not save privacy preferences. ORANGE has not been started."
    ${EndIf}
  ${EndIf}
  ; Updates keep whatever the user chose in Settings.
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\orange.exe" --autostart on'
  ${EndIf}
  ; Unelevated, even if the installer was run as administrator.
  nsis_tauri_utils::RunAsUser "$INSTDIR\orange.exe" ""
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro ORANGE_STOP_DOCK
  ${If} $ORANGETaskbarRestored <> 1
    SetErrorLevel 2
    Abort "Windows taskbar restoration could not be verified. Uninstall stopped before removing ORANGE or recovery data. Retry when Explorer is responding."
  ${EndIf}
  ; Removes the logon task (and an older Run entry), which would otherwise
  ; keep pointing at the deleted orange.exe. Updates keep it.
  ${If} $UpdateMode <> 1
  ${AndIf} ${FileExists} "$INSTDIR\orange.exe"
    ExecWait '"$INSTDIR\orange.exe" --autostart off'
    ; Claude Code would keep calling the deleted file.
    ExecWait '"$INSTDIR\orange.exe" --remove-claude-hooks'
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    SetShellVarContext current
    ; Never erase a recovery record unless restoration has been confirmed.
    ${If} $ORANGETaskbarRestored = 1
      RmDir /r "$LOCALAPPDATA\ORANGE"
    ${EndIf}
    ; Where ORANGE remembers that it starts with Windows.
    DeleteRegKey HKCU "Software\ORANGE"
    ${If} $DeleteAppDataCheckboxState = 1
      RmDir /r "$APPDATA\ORANGE"
    ${EndIf}
  ${EndIf}
!macroend
