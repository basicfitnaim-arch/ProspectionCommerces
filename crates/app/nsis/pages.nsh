; Habillage de l'installateur : une fenêtre sombre, un décor en haut, une question à la fois.
;
; Inclus par installateur.nsi à la place des pages de Tauri. Tout le reste (fichiers, raccourcis, registre, WebView2,
; options /S /P /UPDATE /D) est le gabarit de Tauri, sans changement.
;
; Les dimensions sont écrites pour un écran à 100 %, puis multipliées par $Echelle (100, 125, 150 ou 200).
; Couleurs de design/tokens.css, thème sombre. Les couleurs de Windows sont en BGR : #0e0f11 s'écrit 0x110F0E.

!define NOM_AFFICHE "Prospection commerces"
!define FOND "0E0F11"
!define TEXTE "F5F5F7"
!define TEXTE_2 "A3A3A8"
!define LARGEUR 600
!define HAUTEUR 444
!define DECOR 216 ; Hauteur du décor. Les pages occupent le reste.

Caption "${NOM_AFFICHE}"
UninstallCaption "${NOM_AFFICHE}"
AutoCloseWindow true ; ne vaut que pour l'installation, voir NSIS_HOOK_POSTUNINSTALL
ShowInstDetails nevershow
ShowUninstDetails nevershow

Var Echelle
Var PoliceTitre
Var PoliceTexte
Var PoliceBouton
Var PoliceNote
Var ImageFond
Var ImageBouton
Var Page
Var Controle
Var Y
Var H
Var X
Var L
Var CaseRaccourci
Var Raccourci     ; 1 : créer le raccourci du bureau
Var TexteDossier
Var OuvrirApp     ; 1 : ouvrir l'app en quittant
Var LibelleAction
Var Titre
Var SousTitre

!define Mesure "!insertmacro Mesure"
!macro Mesure sortie valeur
  IntOp ${sortie} ${valeur} * $Echelle
  IntOp ${sortie} ${sortie} / 100
!macroend

!macro Police sortie pixels graisse
  ${Mesure} $0 ${pixels}
  System::Call 'gdi32::CreateFontW(i -$0, i 0, i 0, i 0, i ${graisse}, i 0, i 0, i 0, i 1, i 0, i 0, i 5, i 0, w "Segoe UI") p .r1'
  StrCpy ${sortie} $1
!macroend

; Lit un PNG et rend une image pour Windows, posée sur le fond.
!macro LireImage sortie fichier
  System::Call 'gdiplus::GdipCreateBitmapFromFile(w "$PLUGINSDIR\${fichier}", *p .r0) i .r1'
  System::Call 'gdiplus::GdipCreateHBITMAPFromBitmap(p r0, *p .r2, i 0xFF${FOND}) i .r1'
  System::Call 'gdiplus::GdipDisposeImage(p r0)'
  StrCpy ${sortie} $2
!macroend

; Un texte de la page, sur toute la largeur moins les marges.
!macro Ecrire y hauteur couleur police libelle
  ${Mesure} $X 40
  ${Mesure} $Y ${y}
  ${Mesure} $L 520
  ${Mesure} $H ${hauteur}
  nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_CENTER}|${SS_NOPREFIX} 0 $X $Y $L $H "${libelle}"
  Pop $Controle
  SendMessage $Controle ${WM_SETFONT} ${police} 1
  SetCtlColors $Controle ${couleur} ${FOND}
!macroend

; nsDialogs écrit le texte d'un lien en haut à gauche : le contrôle prend donc la taille exacte de son texte, mesurée
; avec la police du poste, puis se place au milieu de la fenêtre et de la ligne.
!macro Centrer police y hauteur
  System::Call 'user32::GetDC(p $Controle) p .r1'
  System::Call 'gdi32::SelectObject(p r1, p ${police}) p .r2'
  System::Call 'user32::GetWindowTextLengthW(p $Controle) i .r3'
  System::Call 'user32::GetWindowTextW(p $Controle, w .r4, i ${NSIS_MAX_STRLEN})'
  System::Call '*(i, i) p .r5'
  System::Call 'gdi32::GetTextExtentPoint32W(p r1, w r4, i r3, p r5)'
  System::Call '*$5(i .r6, i .r7)'
  System::Free $5
  System::Call 'gdi32::SelectObject(p r1, p r2)'
  System::Call 'user32::ReleaseDC(p $Controle, p r1)'
  ${Mesure} $X ${LARGEUR}
  IntOp $X $X - $6
  IntOp $X $X / 2
  ${Mesure} $Y ${y}
  ${Mesure} $H ${hauteur}
  IntOp $H $H - $7
  IntOp $H $H / 2
  IntOp $Y $Y + $H
  System::Call 'user32::SetWindowPos(p $Controle, p 0, i $X, i $Y, i r6, i r7, i 0x14)'
!macroend

; Un lien discret : un vrai bouton pour le clavier et les lecteurs d'écran.
!macro Lien y libelle fonction
  ${NSD_CreateLink} 0 0 10 10 "${libelle}"
  Pop $Controle
  SendMessage $Controle ${WM_SETFONT} $PoliceNote 1
  SetCtlColors $Controle ${TEXTE} ${FOND}
  ${NSD_OnClick} $Controle ${fonction}
  !insertmacro Centrer $PoliceNote ${y} 20
!macroend

; Le bouton principal : le libellé est créé avant l'image, donc dessiné devant. Le clavier part du vrai bouton de
; Windows, hors de la fenêtre : Entrée valide, sans cadre de sélection au départ.
!macro BoutonPrincipal y libelle fonction
  ${NSD_CreateLink} 0 0 10 10 "${libelle}"
  Pop $Controle
  SendMessage $Controle ${WM_SETFONT} $PoliceBouton 1
  SetCtlColors $Controle 111113 ${TEXTE}
  ${NSD_OnClick} $Controle ${fonction}
  !insertmacro Centrer $PoliceBouton ${y} 40
  ${Mesure} $X 190
  ${Mesure} $Y ${y}
  ${Mesure} $L 220
  ${Mesure} $H 40
  nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_BITMAP}|${SS_NOTIFY} 0 $X $Y $L $H ""
  Pop $Controle
  SendMessage $Controle ${STM_SETIMAGE} ${IMAGE_BITMAP} $ImageBouton
  ${NSD_OnClick} $Controle ${fonction}
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${WM_SETTEXT} 0 "STR:${libelle}"
  ${NSD_SetFocus} $0
!macroend

!macro OuvrirPage
  nsDialogs::Create 1018
  Pop $Page
  SetCtlColors $Page ${TEXTE} ${FOND}
!macroend

; Fonctions communes à l'installateur (UN vide) et au désinstallateur (UN = "un.").
!macro Habillage UN
Function ${UN}Habiller
  System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i .r0'
  StrCpy $Echelle 100
  ${If} $0 >= 180
    StrCpy $Echelle 200
  ${ElseIf} $0 >= 132
    StrCpy $Echelle 150
  ${ElseIf} $0 >= 108
    StrCpy $Echelle 125
  ${EndIf}

  InitPluginsDir
  ${Select} $Echelle
    ${Case} 100
      File "/oname=$PLUGINSDIR\fond.png" "${TAURIDIR}\nsis\fond-100.png"
      File "/oname=$PLUGINSDIR\bouton.png" "${TAURIDIR}\nsis\bouton-100.png"
    ${Case} 125
      File "/oname=$PLUGINSDIR\fond.png" "${TAURIDIR}\nsis\fond-125.png"
      File "/oname=$PLUGINSDIR\bouton.png" "${TAURIDIR}\nsis\bouton-125.png"
    ${Case} 150
      File "/oname=$PLUGINSDIR\fond.png" "${TAURIDIR}\nsis\fond-150.png"
      File "/oname=$PLUGINSDIR\bouton.png" "${TAURIDIR}\nsis\bouton-150.png"
    ${Case} 200
      File "/oname=$PLUGINSDIR\fond.png" "${TAURIDIR}\nsis\fond-200.png"
      File "/oname=$PLUGINSDIR\bouton.png" "${TAURIDIR}\nsis\bouton-200.png"
  ${EndSelect}
  System::Call '*(i 1, p 0, i 0, i 0) p .r3'
  System::Call 'gdiplus::GdiplusStartup(*p .r4, p r3, p 0)'
  System::Free $3
  !insertmacro LireImage $ImageFond "fond.png"
  !insertmacro LireImage $ImageBouton "bouton.png"

  !insertmacro Police $PoliceTitre 25 600
  !insertmacro Police $PoliceTexte 14 400
  !insertmacro Police $PoliceBouton 14 600
  !insertmacro Police $PoliceNote 12 400

  ; Barre de titre sombre (Windows 10), puis de la couleur du fond (Windows 11). Sans effet ailleurs.
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 20, *i 1, i 4)'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 35, *i 0x110F0E, i 4)'

  ; Les boutons et l'en-tête de Windows sortent de la fenêtre. Ils restent actifs : Entrée et Échap marchent.
  !insertmacro Sortir 1
  !insertmacro Sortir 2
  !insertmacro Sortir 3
  !insertmacro Sortir 1028
  !insertmacro Sortir 1034
  !insertmacro Sortir 1035
  !insertmacro Sortir 1036
  !insertmacro Sortir 1037
  !insertmacro Sortir 1038
  !insertmacro Sortir 1039
  !insertmacro Sortir 1045
  !insertmacro Sortir 1046
  !insertmacro Sortir 1256
  SetCtlColors $HWNDPARENT ${TEXTE} ${FOND}

  ; Taille de la fenêtre, bordure et barre de titre comprises, au centre de l'écran.
  ${Mesure} $L ${LARGEUR}
  ${Mesure} $H ${HAUTEUR}
  System::Call '*(i, i, i, i) p .r0'
  System::Call 'user32::GetWindowRect(p $HWNDPARENT, p r0)'
  System::Call '*$0(i .r1, i .r2, i .r3, i .r4)'
  IntOp $5 $3 - $1
  IntOp $6 $4 - $2
  System::Call 'user32::GetClientRect(p $HWNDPARENT, p r0)'
  System::Call '*$0(i, i, i .r3, i .r4)'
  IntOp $5 $5 - $3
  IntOp $5 $5 + $L
  IntOp $6 $6 - $4
  IntOp $6 $6 + $H
  ; Zone de travail : l'écran sans la barre des tâches.
  System::Call 'user32::SystemParametersInfoW(i 0x30, i 0, p r0, i 0)'
  System::Call '*$0(i .r1, i .r2, i .r3, i .r4)'
  System::Free $0
  IntOp $1 $1 + $3
  IntOp $1 $1 - $5
  IntOp $1 $1 / 2
  IntOp $2 $2 + $4
  IntOp $2 $2 - $6
  IntOp $2 $2 / 2
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i r1, i r2, i r5, i r6, i 0x14)'

  ; Le décor appartient à la fenêtre : il ne bouge pas d'une page à l'autre.
  ${Mesure} $Y ${DECOR}
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "", i ${DEFAULT_STYLES}|${SS_BITMAP}, i 0, i 0, i $L, i $Y, p $HWNDPARENT, p 0, p 0, p 0) p .r0'
  SendMessage $0 ${STM_SETIMAGE} ${IMAGE_BITMAP} $ImageFond
  IntOp $H $H - $Y
  GetDlgItem $0 $HWNDPARENT 1018
  System::Call 'user32::SetWindowPos(p r0, p 0, i 0, i $Y, i $L, i $H, i 0x14)'
FunctionEnd

Function ${UN}Suivant
  Pop $0
  SendMessage $HWNDPARENT ${WM_COMMAND} 1 0
FunctionEnd

Function ${UN}Fermer
  Pop $0
  SendMessage $HWNDPARENT ${WM_CLOSE} 0 0
FunctionEnd

; Page d'avancement. En mise à jour, c'est la seule affichée. En cas d'échec, elle reste ouverte et la raison s'écrit
; sous la barre : le titre doit donc rester vrai dans les deux cas.
Function ${UN}MontrerAvancement
  FindWindow $Page "#32770" "" $HWNDPARENT
  ${Mesure} $Y ${DECOR}
  ${Mesure} $L ${LARGEUR}
  ${Mesure} $H ${HAUTEUR}
  IntOp $H $H - $Y
  System::Call 'user32::SetWindowPos(p $Page, p 0, i 0, i $Y, i $L, i $H, i 0x14)'
  SetCtlColors $Page ${TEXTE} ${FOND}

  ${Mesure} $X 40
  ${Mesure} $L 520
  ${Mesure} $H 34
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "$Titre", i ${DEFAULT_STYLES}|${SS_CENTER}, i $X, i 0, i $L, i $H, p $Page, p 0, p 0, p 0) p .r0'
  SendMessage $0 ${WM_SETFONT} $PoliceTitre 1
  SetCtlColors $0 ${TEXTE} ${FOND}

  GetDlgItem $0 $Page 1004
  System::Call 'uxtheme::SetWindowTheme(p r0, w " ", w " ")'
  System::Call 'user32::GetWindowLongW(p r0, i -16) i .r1'
  IntOp $1 $1 & 0xFF7FFFFF ; sans bordure
  System::Call 'user32::SetWindowLongW(p r0, i -16, i r1)'
  System::Call 'user32::SetWindowLongW(p r0, i -20, i 0)'
  SendMessage $0 0x409 0 0xF7F5F5 ; PBM_SETBARCOLOR
  SendMessage $0 0x2001 0 0x2E2B2A ; PBM_SETBKCOLOR
  ${Mesure} $X 140
  ${Mesure} $Y 66
  ${Mesure} $L 320
  ${Mesure} $H 6
  System::Call 'user32::SetWindowPos(p r0, p 0, i $X, i $Y, i $L, i $H, i 0x34)'

  GetDlgItem $0 $Page 1006
  System::Call 'user32::SetWindowLongW(p r0, i -16, i ${DEFAULT_STYLES}|${SS_CENTER}|${SS_NOPREFIX})'
  SendMessage $0 ${WM_SETFONT} $PoliceNote 1
  SetCtlColors $0 ${TEXTE_2} ${FOND}
  ${Mesure} $X 60
  ${Mesure} $Y 84
  ${Mesure} $L 480
  ${Mesure} $H 60
  System::Call 'user32::SetWindowPos(p r0, p 0, i $X, i $Y, i $L, i $H, i 0x34)'

  !insertmacro Cacher 1016
  !insertmacro Cacher 1027
FunctionEnd

!macroend

!macro Sortir id
  GetDlgItem $0 $HWNDPARENT ${id}
  System::Call 'user32::SetWindowPos(p r0, p 0, i -3000, i -3000, i 0, i 0, i 0x15)'
!macroend

!macro Cacher id
  GetDlgItem $0 $Page ${id}
  ShowWindow $0 ${SW_HIDE}
!macroend

!insertmacro Habillage ""
!insertmacro Habillage "un."

!define MUI_CUSTOMFUNCTION_GUIINIT Habiller
!define MUI_CUSTOMFUNCTION_UNGUIINIT un.Habiller

; ---------------------------------------------------------------- Installation

; 1. Accueil : installer, mettre à jour ou réinstaller, selon ce qui est déjà là.
Page custom Accueil QuitterAccueil

Function Accueil
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}

  StrCpy $Titre "${NOM_AFFICHE}"
  StrCpy $SousTitre "Trouvez les commerces qui ont besoin d’un site."
  StrCpy $LibelleAction "Installer"
  ReadRegStr $ExistingVersion SHCTX "${UNINSTKEY}" "DisplayVersion"
  StrCpy $VersionCompareResult 1
  ${If} $ExistingVersion != ""
    nsis_tauri_utils::SemverCompare "${VERSION}" $ExistingVersion
    Pop $VersionCompareResult
    ${If} $VersionCompareResult = 1
      StrCpy $SousTitre "La version $ExistingVersion va passer à la ${VERSION}. Vos données restent en place."
      StrCpy $LibelleAction "Mettre à jour"
    ${ElseIf} $VersionCompareResult = 0
      StrCpy $SousTitre "La version ${VERSION} est déjà installée. Vos données restent en place."
      StrCpy $LibelleAction "Réinstaller"
    ${Else}
      StrCpy $Titre "Déjà plus récente"
      StrCpy $SousTitre "La version $ExistingVersion est installée, plus récente que celle-ci (${VERSION})."
      StrCpy $LibelleAction "Fermer"
    ${EndIf}
  ${EndIf}

  !insertmacro OuvrirPage
  !insertmacro Ecrire 0 34 ${TEXTE} $PoliceTitre "$Titre"
  !insertmacro Ecrire 38 22 ${TEXTE_2} $PoliceTexte "$SousTitre"

  ${If} $VersionCompareResult = -1
    !insertmacro BoutonPrincipal 80 "$LibelleAction" Fermer
    nsDialogs::Show
    Return
  ${EndIf}
  !insertmacro BoutonPrincipal 80 "$LibelleAction" Suivant

  ${If} $ExistingVersion == ""
    ; La case ne montre que son carré : Windows écrirait son texte en noir. Le texte est un lien juste à côté.
    ${If} $Raccourci == ""
      StrCpy $Raccourci 1
    ${EndIf}
    ${Mesure} $X 214
    ${Mesure} $Y 137
    ${Mesure} $L 16
    ${NSD_CreateCheckbox} $X $Y $L $L "Raccourci sur le bureau"
    Pop $CaseRaccourci
    System::Call 'uxtheme::SetWindowTheme(p $CaseRaccourci, w "DarkMode_Explorer", p 0)'
    SetCtlColors $CaseRaccourci ${TEXTE} ${FOND}
    ${NSD_SetState} $CaseRaccourci $Raccourci
    ${Mesure} $X 238
    ${Mesure} $Y 137
    ${Mesure} $L 160
    ${Mesure} $H 18
    nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_NOTIFY} 0 $X $Y $L $H "Raccourci sur le bureau"
    Pop $Controle
    SendMessage $Controle ${WM_SETFONT} $PoliceNote 1
    SetCtlColors $Controle ${TEXTE} ${FOND}
    ${NSD_OnClick} $Controle BasculerRaccourci

    !insertmacro Ecrire 168 18 ${TEXTE_2} $PoliceNote ""
    StrCpy $TexteDossier $Controle
    Call EcrireDossier
    !insertmacro Lien 187 "Choisir un autre dossier" ChoisirDossier
  ${Else}
    StrCpy $CaseRaccourci ""
    StrCpy $Raccourci 0
  ${EndIf}
  nsDialogs::Show
FunctionEnd

Function BasculerRaccourci
  Pop $0
  SendMessage $CaseRaccourci ${BM_CLICK} 0 0
FunctionEnd

Function EcrireDossier
  ; Un chemin trop long est raccourci au milieu par Windows (SS_PATHELLIPSIS).
  System::Call 'user32::SetWindowLongW(p $TexteDossier, i -16, i ${DEFAULT_STYLES}|0x8000|${SS_CENTER}|${SS_NOPREFIX})'
  ${NSD_SetText} $TexteDossier "Pour vous seul, dans $INSTDIR"
FunctionEnd

Function ChoisirDossier
  Pop $0
  ${GetParent} "$INSTDIR" $1
  nsDialogs::SelectFolderDialog "Où ranger ${NOM_AFFICHE} ?" "$1"
  Pop $1
  ${If} $1 != error
    ; Toujours un dossier à part : la désinstallation retire ce dossier.
    ${GetFileName} "$1" $2
    ${If} $2 == "${PRODUCTNAME}"
      StrCpy $INSTDIR "$1"
    ${Else}
      ${GetParent} "$1\x" $1 ; retire la barre finale de « D:\ »
      StrCpy $INSTDIR "$1\${PRODUCTNAME}"
    ${EndIf}
    Call EcrireDossier
  ${EndIf}
FunctionEnd

Function QuitterAccueil
  ${If} $VersionCompareResult = -1
    Quit
  ${EndIf}
  ${If} $CaseRaccourci != ""
    ${NSD_GetState} $CaseRaccourci $Raccourci
  ${EndIf}
FunctionEnd

; Exigé par le gabarit pour le raccourci du menu Démarrer. Jamais affichée.
!define MUI_PAGE_CUSTOMFUNCTION_PRE Skip
!insertmacro MUI_PAGE_STARTMENU Application $AppStartMenuFolder

; 2. Avancement
!define MUI_PAGE_CUSTOMFUNCTION_SHOW MontrerInstallation
!insertmacro MUI_PAGE_INSTFILES

Function MontrerInstallation
  StrCpy $Titre "Installation"
  Call MontrerAvancement
FunctionEnd

; 3. Fin
Page custom Fin QuitterFin

Function Fin
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
  ${If} $Raccourci = 1
    Call CreateOrUpdateDesktopShortcut
  ${EndIf}
  !insertmacro OuvrirPage
  !insertmacro Ecrire 0 34 ${TEXTE} $PoliceTitre "C’est prêt"
  !insertmacro Ecrire 38 22 ${TEXTE_2} $PoliceTexte "La version ${VERSION} est installée."
  StrCpy $OuvrirApp 1
  !insertmacro BoutonPrincipal 80 "Ouvrir l’application" Suivant
  !insertmacro Lien 137 "Fermer" FermerSansOuvrir
  nsDialogs::Show
FunctionEnd

Function FermerSansOuvrir
  Pop $0
  StrCpy $OuvrirApp 0
  SendMessage $HWNDPARENT ${WM_COMMAND} 1 0
FunctionEnd

Function QuitterFin
  ${If} $OuvrirApp = 1
    Call RunMainBinary
  ${EndIf}
FunctionEnd

Function RunMainBinary
  nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
FunctionEnd

; ------------------------------------------------------------- Désinstallation

UninstPage custom un.Accueil un.QuitterAccueil

Function un.Accueil
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
  !insertmacro OuvrirPage
  !insertmacro Ecrire 0 34 ${TEXTE} $PoliceTitre "Désinstaller ${NOM_AFFICHE} ?"
  !insertmacro Ecrire 38 22 ${TEXTE_2} $PoliceTexte "Vos commerces et votre suivi restent sur l’ordinateur, sauf si vous cochez la case."
  !insertmacro BoutonPrincipal 80 "Désinstaller" un.Suivant
  ${Mesure} $X 186
  ${Mesure} $Y 137
  ${Mesure} $L 16
  ${NSD_CreateCheckbox} $X $Y $L $L "$(deleteAppData)"
  Pop $DeleteAppDataCheckbox
  System::Call 'uxtheme::SetWindowTheme(p $DeleteAppDataCheckbox, w "DarkMode_Explorer", p 0)'
  SetCtlColors $DeleteAppDataCheckbox ${TEXTE} ${FOND}
  ${If} $DeleteAppDataCheckboxState = 1 ; coché d'avance par /DELETEAPPDATA
    ${NSD_Check} $DeleteAppDataCheckbox
  ${EndIf}
  ${Mesure} $X 210
  ${Mesure} $L 240
  ${Mesure} $H 18
  nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_NOTIFY} 0 $X $Y $L $H "$(deleteAppData)"
  Pop $Controle
  SendMessage $Controle ${WM_SETFONT} $PoliceNote 1
  SetCtlColors $Controle ${TEXTE} ${FOND}
  ${NSD_OnClick} $Controle un.BasculerDonnees
  !insertmacro Lien 172 "Annuler" un.Fermer
  nsDialogs::Show
FunctionEnd

Function un.BasculerDonnees
  Pop $0
  SendMessage $DeleteAppDataCheckbox ${BM_CLICK} 0 0
FunctionEnd

Function un.QuitterAccueil
  ${NSD_GetState} $DeleteAppDataCheckbox $DeleteAppDataCheckboxState
FunctionEnd

!define MUI_PAGE_CUSTOMFUNCTION_SHOW un.MontrerDesinstallation
!insertmacro MUI_UNPAGE_INSTFILES

Function un.MontrerDesinstallation
  StrCpy $Titre "Désinstallation"
  Call un.MontrerAvancement
FunctionEnd

!macro NSIS_HOOK_POSTUNINSTALL
  SetAutoClose true
!macroend

UninstPage custom un.Fin

Function un.Fin
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    Abort
  ${EndIf}
  !insertmacro OuvrirPage
  !insertmacro Ecrire 0 34 ${TEXTE} $PoliceTitre "C’est désinstallé"
  ${If} $DeleteAppDataCheckboxState = 1
    !insertmacro Ecrire 38 22 ${TEXTE_2} $PoliceTexte "Vos données ont été supprimées aussi."
  ${Else}
    !insertmacro Ecrire 38 22 ${TEXTE_2} $PoliceTexte "Vos données sont toujours là si vous réinstallez l’application."
  ${EndIf}
  !insertmacro BoutonPrincipal 80 "Fermer" un.Suivant
  nsDialogs::Show
FunctionEnd
