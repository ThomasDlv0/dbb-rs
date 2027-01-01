; Étapes ajoutées à l'installateur Windows (voir `installerHooks` dans tauri.conf.json).

; Les programmes mis de côté par une installation précédente, si plus rien ne s'en sert.
!macro DBB_DELETE_SET_ASIDE
  Delete "$INSTDIR\${MAINBINARYNAME}-ancien-*.exe"
  ClearErrors
!macroend

; Jusqu'à la 0.6.1, l'éditeur affiché par Windows était « github » : Tauri le tirait de
; l'identifiant. L'installateur retient le dossier de DBB sous le nom de l'éditeur. Sans cette
; étape, une mise à jour ne retrouverait pas un dossier choisi à la main, et installerait un
; second DBB dans le dossier habituel.
!macro NSIS_HOOK_PREINSTALL
  Push $R9
  ReadRegStr $R9 SHCTX "Software\github\${PRODUCTNAME}" ""
  ${If} $R9 != ""
    ; Un autre dossier vient d'être choisi dans l'installateur : c'est lui qui compte.
    ${If} $INSTDIR == "$LOCALAPPDATA\${PRODUCTNAME}"
    ${AndIf} $R9 != $INSTDIR
      StrCpy $INSTDIR $R9
      SetOutPath $INSTDIR
      ; Le dossier habituel vient d'être créé pour rien : on le retire s'il est vide.
      RMDir "$LOCALAPPDATA\${PRODUCTNAME}"
    ${EndIf}
    DeleteRegKey SHCTX "Software\github\${PRODUCTNAME}"
  ${EndIf}

  ; L'app d'une IA branchée sur DBB garde son programme ouvert (`dbb --mcp`). L'installateur
  ; attendrait 30 secondes avant de le fermer de force, et renoncerait sur un PC ARM, où un service
  ; de Windows le tient aussi. Mais un programme ouvert peut être renommé : l'IA continue avec
  ; l'ancien, et le nouveau prend sa place.
  !insertmacro DBB_DELETE_SET_ASIDE
  ; DBB lui-même, s'il est ouvert, est fermé comme d'habitude. Quand il se met à jour, il l'est
  ; déjà, ou presque.
  FindWindow $R9 "${BUNDLEID}-sic"
  ${If} $UpdateMode = 1
  ${OrIf} $R9 = 0
    System::Call "kernel32::GetTickCount() i .R9"
    Rename "$INSTDIR\${MAINBINARYNAME}.exe" "$INSTDIR\${MAINBINARYNAME}-ancien-$R9.exe"
    ClearErrors
  ${EndIf}
  Pop $R9
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro DBB_DELETE_SET_ASIDE
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro DBB_DELETE_SET_ASIDE
!macroend
