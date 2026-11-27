; CodeSkill LockDown NSIS Installer Hooks
; Supports both Admin (per-machine + LocalSystem service) and Non-Admin (per-user HKCU + CreateDesktopW) installs.

!macro NSIS_HOOK_POSTINSTALL
  ; Bundle Reset Utility and Helper Service if present in build output
  SetOutPath "$INSTDIR"
  File /nonfatal /oname=CodeSkillLockDown.ResetUtility.exe "..\reset_utility.exe"
  File /nonfatal /oname=CodeSkillLockDown.ResetUtility.exe "..\..\release\reset_utility.exe"
  File /nonfatal /oname=CodeSkillLockDown.ResetUtility.exe "target\release\reset_utility.exe"
  File /nonfatal /oname=CodeSkillLockDown.ResetUtility.exe "target\x86_64-pc-windows-msvc\release\reset_utility.exe"
  File /nonfatal "..\..\..\..\service\target\release\CodeSkillLockDownService.exe"
  File /nonfatal "..\..\..\..\service\target\x86_64-pc-windows-msvc\release\CodeSkillLockDownService.exe"
  File /nonfatal "..\service\target\release\CodeSkillLockDownService.exe"
  File /nonfatal "..\service\target\x86_64-pc-windows-msvc\release\CodeSkillLockDownService.exe"

  ; Create Start Menu shortcut for the Reset Utility
  ${If} ${FileExists} "$INSTDIR\CodeSkillLockDown.ResetUtility.exe"
    CreateDirectory "$SMPROGRAMS\CodeSkill LockDown"
    CreateShortCut "$SMPROGRAMS\CodeSkill LockDown\Reset CodeSkill LockDown.lnk" "$INSTDIR\CodeSkillLockDown.ResetUtility.exe" "" "$INSTDIR\CodeSkillLockDown.ResetUtility.exe" 0
  ${EndIf}

  ; Register CodeSkillLockDownService only when installed with Admin privileges.
  ; Non-admin per-user installs fall back gracefully to HKCU + CreateDesktopW.
  UserInfo::GetAccountType
  Pop $0
  ${If} $0 == "Admin"
    ${If} ${FileExists} "$INSTDIR\CodeSkillLockDownService.exe"
      nsExec::ExecToLog 'sc.exe stop CodeSkillLockDownService'
      nsExec::ExecToLog 'sc.exe delete CodeSkillLockDownService'
      nsExec::ExecToLog 'sc.exe create CodeSkillLockDownService binPath= "\"$INSTDIR\CodeSkillLockDownService.exe\"" start= auto DisplayName= "CodeSkill LockDown Service"'
      nsExec::ExecToLog 'sc.exe description CodeSkillLockDownService "Enforces system-level kiosk policies and crash recovery for CodeSkill LockDown."'
      nsExec::ExecToLog 'sc.exe start CodeSkillLockDownService'
    ${EndIf}
  ${Else}
    DetailPrint "Non-admin per-user install detected: skipping CodeSkillLockDownService registration (using HKCU + CreateDesktopW fallback)."
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  UserInfo::GetAccountType
  Pop $0
  ${If} $0 == "Admin"
    nsExec::ExecToLog 'sc.exe stop CodeSkillLockDownService'
    nsExec::ExecToLog 'sc.exe delete CodeSkillLockDownService'
  ${EndIf}

  Delete "$SMPROGRAMS\CodeSkill LockDown\Reset CodeSkill LockDown.lnk"
  RMDir "$SMPROGRAMS\CodeSkill LockDown"
  Delete "$INSTDIR\CodeSkillLockDownService.exe"
  Delete "$INSTDIR\CodeSkillLockDown.ResetUtility.exe"
!macroend
