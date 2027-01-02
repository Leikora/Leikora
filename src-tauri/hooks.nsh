!define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    RmDir /r "$LOCALAPPDATA\Leikora\data"
    RmDir "$LOCALAPPDATA\Leikora"
  ${EndIf}
!macroend
