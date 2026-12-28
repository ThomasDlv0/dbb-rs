; Étapes ajoutées à l'installateur Windows (voir `installerHooks` dans tauri.conf.json).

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
  Pop $R9
!macroend
