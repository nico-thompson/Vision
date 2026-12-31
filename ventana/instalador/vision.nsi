; Instalador de Visión con la ventana nueva: un solo programa, sin WebView2.
; Armar: makensis -DVERSION=0.4.1 -DEXE=<ruta de vision.exe> -DSALIDA=<ruta del instalador> vision.nsi
Unicode true
Target amd64-unicode
ManifestDPIAware true
ManifestSupportedOS Win10
RequestExecutionLevel admin
SetCompressor /SOLID lzma
!include MUI2.nsh
!include LogicLib.nsh
!include WinVer.nsh
!include FileFunc.nsh
!include x64.nsh
!define CLAVE "Software\Microsoft\Windows\CurrentVersion\Uninstall\Vision"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
Name "Visión"
OutFile "${SALIDA}"
InstallDir "$PROGRAMFILES64\Vision"
BrandingText "Visión ${VERSION}"
VIProductVersion "${VERSION}.0"
VIFileVersion "${VERSION}.0"
VIAddVersionKey /LANG=0 "ProductName" "Visión"
VIAddVersionKey /LANG=0 "CompanyName" "Nico Thompson"
VIAddVersionKey /LANG=0 "FileDescription" "Instalador de Visión"
VIAddVersionKey /LANG=0 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "LegalCopyright" "© 2026 Nico Thompson"
!define MUI_ICON "..\ui\icon.ico"
!define MUI_UNICON "..\ui\icon.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "costado.bmp"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "$(HOLA)"
!define MUI_WELCOMEPAGE_TEXT "$(HOLA_T)"
!define MUI_PAGE_CUSTOMFUNCTION_PRE SoloInstalar
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE Cerrar
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
; Se abre a través del Explorador: así Visión no hereda el permiso de administrador del instalador.
!define MUI_FINISHPAGE_TITLE "$(LISTA)"
!define MUI_FINISHPAGE_TEXT "$(LISTA_T)"
!define MUI_PAGE_CUSTOMFUNCTION_PRE SoloInstalar
!define MUI_FINISHPAGE_RUN ""
!define MUI_FINISHPAGE_RUN_FUNCTION Abrir
!define MUI_FINISHPAGE_RUN_TEXT "$(ABRIR)"
!define MUI_FINISHPAGE_SHOWREADME ""
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(ESCRITORIO)"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION Escritorio
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!include textos.nsh

; Con /ACTUALIZA lo abrió Visión, y la persona ya dijo que sí ahí: se ve solo la barra, y al terminar Visión se abre sola.
Var ACTUALIZA

; La cierra solo si la persona dice que sí, igual que "Salir del todo" del reloj. Nunca la corta por la fuerza.
!macro CERRAR
  mira:
  System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "Local\Vision.Unica") p .r0'
  ${If} $0 P<> 0
    System::Call 'kernel32::CloseHandle(p r0)'
    ${If} ${Silent}
      SetErrorLevel 2
      Abort
    ${EndIf}
    ${If} $ACTUALIZA != 1
      MessageBox MB_OKCANCEL|MB_ICONQUESTION "$(ABIERTA)" IDOK cierra
        Abort
    ${EndIf}
    cierra:
    FindWindow $1 "Vision.Reloj"
    ${If} $1 P<> 0
      System::Call 'user32::PostMessageW(p r1, i 0x10, p 0, p 0)'
    ${EndIf}
    StrCpy $2 0
    espera:
      Sleep 250
      IntOp $2 $2 + 1
      System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "Local\Vision.Unica") p .r0'
      ${If} $0 P<> 0
        System::Call 'kernel32::CloseHandle(p r0)'
        IntCmp $2 40 0 espera 0
        MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(NOCIERRA)" IDRETRY mira
        Abort
      ${EndIf}
  ${EndIf}
!macroend

; Con ventanas, recién se fija al tocar Instalar: primero va la bienvenida.
Function Cerrar
  !insertmacro CERRAR
FunctionEnd
Function SoloInstalar
  ${If} $ACTUALIZA == 1
    Abort
  ${EndIf}
FunctionEnd
Function .onInstSuccess
  ${If} $ACTUALIZA == 1
    Call Abrir
  ${EndIf}
FunctionEnd
Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_OK|MB_ICONSTOP "$(SOLO64)"
    Abort
  ${EndIf}
  SetRegView 64
  SetShellVarContext all
  StrCpy $ACTUALIZA 0
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/ACTUALIZA" $1
  ${IfNot} ${Errors}
    StrCpy $ACTUALIZA 1
    SetAutoClose true
  ${EndIf}
  ${If} ${Silent}
  ${OrIf} $ACTUALIZA == 1
    Call Cerrar
  ${EndIf}
FunctionEnd
Function un.onInit
  SetRegView 64
  SetShellVarContext all
  !insertmacro CERRAR
FunctionEnd
Function Abrir
  Exec '"$WINDIR\explorer.exe" "$INSTDIR\vision.exe"'
FunctionEnd
Function Escritorio
  CreateShortcut "$DESKTOP\Visión.lnk" "$INSTDIR\vision.exe"
FunctionEnd

Section "Visión" SEC
  SetOutPath "$INSTDIR"
  File "/oname=vision.exe" "${EXE}"
  File "/oname=LEEME.txt" "${LEEME}"
!ifdef VOZ
  !include "${VOZ}/voz-poner.nsh"
!endif
  WriteUninstaller "$INSTDIR\desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\Visión.lnk" "$INSTDIR\vision.exe"
  WriteRegStr HKLM "${CLAVE}" "DisplayName" "Visión"
  WriteRegStr HKLM "${CLAVE}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${CLAVE}" "Publisher" "Nico Thompson"
  WriteRegStr HKLM "${CLAVE}" "DisplayIcon" "$INSTDIR\vision.exe"
  WriteRegStr HKLM "${CLAVE}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${CLAVE}" "UninstallString" '"$INSTDIR\desinstalar.exe"'
  WriteRegStr HKLM "${CLAVE}" "QuietUninstallString" '"$INSTDIR\desinstalar.exe" /S'
  WriteRegDWORD HKLM "${CLAVE}" "NoModify" 1
  WriteRegDWORD HKLM "${CLAVE}" "NoRepair" 1
  SectionGetSize ${SEC} $0
  WriteRegDWORD HKLM "${CLAVE}" "EstimatedSize" $0
  ; Solo anota la respuesta: la aplica Visión la primera vez que se abre (Motor::primera_vez), en la cuenta correcta.
  ${IfNot} ${FileExists} "$INSTDIR\arranque.txt"
  ${AndIfNot} ${Silent}
  ${AndIf} $ACTUALIZA != 1
    StrCpy $2 "no"
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "$(ARRANQUE)" IDNO sin
      StrCpy $2 "si"
    sin:
    FileOpen $0 "$INSTDIR\arranque.txt" w
    FileWrite $0 $2
    FileClose $0
  ${EndIf}
SectionEnd

; Saca solo lo que puso el instalador, por su nombre. Los datos de la persona no se tocan.
Section Uninstall
  ReadRegStr $0 HKCU "${RUN}" "Vision"
  ${If} $0 == '"$INSTDIR\vision.exe" --segundo-plano'
    DeleteRegValue HKCU "${RUN}" "Vision"
  ${EndIf}
  Delete "$SMPROGRAMS\Visión.lnk"
  Delete "$DESKTOP\Visión.lnk"
  Delete "$INSTDIR\vision.exe"
  Delete "$INSTDIR\LEEME.txt"
  Delete "$INSTDIR\arranque.txt"
!ifdef VOZ
  !include "${VOZ}/voz-sacar.nsh"
!endif
  Delete "$INSTDIR\desinstalar.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "${CLAVE}"
  ${IfNot} ${Silent}
    MessageBox MB_OK|MB_ICONINFORMATION "$(QUEDAN)"
  ${EndIf}
SectionEnd
