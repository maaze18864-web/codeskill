; CodeSkill LockDown NSIS Installer Hooks
; Supports per-machine and per-user installation.

!macro NSIS_HOOK_POSTINSTALL
  ; Bundle the Reset Utility for recovery from older installations.
  SetOutPath "$INSTDIR"
  File /nonfatal /oname=CodeSkillLockDown.ResetUtility.exe "..\reset_utility.exe"
  File /nonfatal /oname=CodeSkillLockDown.ResetUtility.exe "..\..\release\reset_utility.exe"
  File /nonfatal /oname=CodeSkillLockDown.ResetUtility.exe "target\release\reset_utility.exe"
  File /nonfatal /oname=CodeSkillLockDown.ResetUtility.exe "target\x86_64-pc-windows-msvc\release\reset_utility.exe"

  ; Create Start Menu shortcut for the Reset Utility
  ${If} ${FileExists} "$INSTDIR\CodeSkillLockDown.ResetUtility.exe"
    CreateDirectory "$SMPROGRAMS\CodeSkill LockDown"
    CreateShortCut "$SMPROGRAMS\CodeSkill LockDown\Reset CodeSkill LockDown.lnk" "$INSTDIR\CodeSkillLockDown.ResetUtility.exe" "" "$INSTDIR\CodeSkillLockDown.ResetUtility.exe" 0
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
