; Custom NSIS template for Yap with portable-mode support.
; Adapted from Handy's template, itself based on
; tauri-apps/tauri@tauri-v2.9.1 crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi
; Merged with upstream through @tauri-apps/cli 2.12.4 (2026-11-03: utils.nsh's
; CheckIfAppIsRunning takes the exe's path and uses Windows' Restart Manager,
; so Win\RestartManager.nsh is included; FindWixInstall; downgrades checked in
; .onInit; the in-place uninstaller's folder cleaned up). The only
; Yap-specific edits are the
; portable magic string ("Yap Portable Mode"), the comments, and the
; uninstaller's "Delete app data" removing Yap's own data dirs and its saved
; sign-in (Windows Credential Manager), finding the previous install's
; folder after a publisher rename, and the file associations (.md,
; .markdown) registered as "Open with" choices instead of upstream's
; APP_ASSOCIATE, which takes the type's default over.
; Portable changes are marked with "; --- PORTABLE MODE ---" comments, the
; data-dir and sign-in removal with "; --- YAP DATA ---", the previous folder
; with "; --- YAP: PREVIOUS INSTALL DIR ---" (and its two callers), the
; associations with "; --- YAP: FILE ASSOCIATIONS ---" (install and uninstall),
; and Section Install's running-app check with "; --- YAP: NOTHING IN THE WAY ---"
; (retried, then yap.exe renamed aside instead of "Failed to kill Yap").
;
; When upgrading Tauri, diff this file against the new upstream template and
; merge changes while preserving the portable, YAP DATA, PREVIOUS INSTALL
; DIR, FILE ASSOCIATIONS and NOTHING IN THE WAY sections.

Unicode true
ManifestDPIAware true
; Add in `dpiAwareness` `PerMonitorV2` to manifest for Windows 10 1607+ (note this should not affect lower versions since they should be able to ignore this and pick up `dpiAware` `true` set by `ManifestDPIAware true`)
; Currently undocumented on NSIS's website but is in the Docs folder of source tree, see
; https://github.com/kichik/nsis/blob/5fc0b87b819a9eec006df4967d08e522ddd651c9/Docs/src/attributes.but#L286-L300
; https://github.com/tauri-apps/tauri/pull/10106
ManifestDPIAwareness PerMonitorV2

!if "{{compression}}" == "none"
  SetCompress off
!else
  ; Set the compression algorithm. We default to LZMA.
  SetCompressor /SOLID "{{compression}}"
!endif

!include MUI2.nsh
!include FileFunc.nsh
!include x64.nsh
!include WordFunc.nsh
!include "utils.nsh"
!include "FileAssociation.nsh"
!include "Win\COM.nsh"
!include "Win\Propkey.nsh"
!include "Win\RestartManager.nsh"
!include "StrFunc.nsh"
${StrCase}
${StrLoc}

{{#if installer_hooks}}
!include "{{installer_hooks}}"
{{/if}}

!define WEBVIEW2APPGUID "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

!define MANUFACTURER "{{manufacturer}}"
!define PRODUCTNAME "{{product_name}}"
!define VERSION "{{version}}"
!define VERSIONWITHBUILD "{{version_with_build}}"
!define HOMEPAGE "{{homepage}}"
!define INSTALLMODE "{{install_mode}}"
!define LICENSE "{{license}}"
!define INSTALLERICON "{{installer_icon}}"
!define SIDEBARIMAGE "{{sidebar_image}}"
!define HEADERIMAGE "{{header_image}}"
!define MAINBINARYNAME "{{main_binary_name}}"
!define MAINBINARYSRCPATH "{{main_binary_path}}"
!define BUNDLEID "{{bundle_id}}"
!define COPYRIGHT "{{copyright}}"
!define OUTFILE "{{out_file}}"
!define ARCH "{{arch}}"
!define ADDITIONALPLUGINSPATH "{{additional_plugins_path}}"
!define ALLOWDOWNGRADES "{{allow_downgrades}}"
!define DISPLAYLANGUAGESELECTOR "{{display_language_selector}}"
!define INSTALLWEBVIEW2MODE "{{install_webview2_mode}}"
!define WEBVIEW2INSTALLERARGS "{{webview2_installer_args}}"
!define WEBVIEW2BOOTSTRAPPERPATH "{{webview2_bootstrapper_path}}"
!define WEBVIEW2INSTALLERPATH "{{webview2_installer_path}}"
!define MINIMUMWEBVIEW2VERSION "{{minimum_webview2_version}}"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}"
!define MANUKEY "Software\${MANUFACTURER}"
!define MANUPRODUCTKEY "${MANUKEY}\${PRODUCTNAME}"
!define UNINSTALLERSIGNCOMMAND "{{uninstaller_sign_cmd}}"
!define ESTIMATEDSIZE "{{estimated_size}}"
!define STARTMENUFOLDER "{{start_menu_folder}}"

Var PassiveMode
Var UpdateMode
Var NoShortcutMode
Var WixMode
Var OldMainBinaryName

; --- PORTABLE MODE ---
Var PortableMode

Name "${PRODUCTNAME}"
BrandingText "${COPYRIGHT}"
OutFile "${OUTFILE}"

; We don't actually use this value as default install path,
; it's just for nsis to append the product name folder in the directory selector
; https://nsis.sourceforge.io/Reference/InstallDir
!define PLACEHOLDER_INSTALL_DIR "placeholder\${PRODUCTNAME}"
InstallDir "${PLACEHOLDER_INSTALL_DIR}"

VIProductVersion "${VERSIONWITHBUILD}"
VIAddVersionKey "ProductName" "${PRODUCTNAME}"
VIAddVersionKey "FileDescription" "${PRODUCTNAME}"
VIAddVersionKey "LegalCopyright" "${COPYRIGHT}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

# additional plugins
!addplugindir "${ADDITIONALPLUGINSPATH}"

; Uninstaller signing command
!if "${UNINSTALLERSIGNCOMMAND}" != ""
  !uninstfinalize '${UNINSTALLERSIGNCOMMAND}'
!endif

; Handle install mode, `perUser`, `perMachine` or `both`
!if "${INSTALLMODE}" == "perMachine"
  RequestExecutionLevel admin
!endif

!if "${INSTALLMODE}" == "currentUser"
  RequestExecutionLevel user
!endif

!if "${INSTALLMODE}" == "both"
  !define MULTIUSER_MUI
  !define MULTIUSER_INSTALLMODE_INSTDIR "${PRODUCTNAME}"
  !define MULTIUSER_INSTALLMODE_COMMANDLINE
  !if "${ARCH}" == "x64"
    !define MULTIUSER_USE_PROGRAMFILES64
  !else if "${ARCH}" == "arm64"
    !define MULTIUSER_USE_PROGRAMFILES64
  !endif
  !define MULTIUSER_INSTALLMODE_DEFAULT_REGISTRY_KEY "${UNINSTKEY}"
  !define MULTIUSER_INSTALLMODE_DEFAULT_REGISTRY_VALUENAME "CurrentUser"
  !define MULTIUSER_INSTALLMODEPAGE_SHOWUSERNAME
  !define MULTIUSER_INSTALLMODE_FUNCTION RestorePreviousInstallLocation
  !define MULTIUSER_EXECUTIONLEVEL Highest
  !include MultiUser.nsh
!endif

; Installer icon
!if "${INSTALLERICON}" != ""
  !define MUI_ICON "${INSTALLERICON}"
!endif

; Installer sidebar image
!if "${SIDEBARIMAGE}" != ""
  !define MUI_WELCOMEFINISHPAGE_BITMAP "${SIDEBARIMAGE}"
!endif

; Installer header image
!if "${HEADERIMAGE}" != ""
  !define MUI_HEADERIMAGE
  !define MUI_HEADERIMAGE_BITMAP  "${HEADERIMAGE}"
!endif

; Define registry key to store installer language
!define MUI_LANGDLL_REGISTRY_ROOT "HKCU"
!define MUI_LANGDLL_REGISTRY_KEY "${MANUPRODUCTKEY}"
!define MUI_LANGDLL_REGISTRY_VALUENAME "Installer Language"

; Installer pages, must be ordered as they appear
; 1. Welcome Page
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
!insertmacro MUI_PAGE_WELCOME

; 2. License Page (if defined)
!if "${LICENSE}" != ""
  !define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
  !insertmacro MUI_PAGE_LICENSE "${LICENSE}"
!endif

; 3. Install mode (if it is set to `both`)
!if "${INSTALLMODE}" == "both"
  !define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
  !insertmacro MULTIUSER_PAGE_INSTALLMODE
!endif

; --- PORTABLE MODE --- 4. Install type selection page (Normal vs Portable)
Var InstallTypeRadioNormal
Var InstallTypeRadioPortable
Page custom PageInstallType PageLeaveInstallType

Function PageInstallType
  ; Skip for passive/silent/update modes — portable flag is handled via /PORTABLE
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
  ${OrIf} $UpdateMode = 1
    Abort
  ${EndIf}

  !insertmacro MUI_HEADER_TEXT "Choose Install Type" "Select how you want to install ${PRODUCTNAME}."

  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}

  ${NSD_CreateLabel} 0 0 100% 24u "Choose whether to perform a normal installation or a portable installation."
  Pop $0

  ${NSD_CreateRadioButton} 30u 35u -30u 12u "Normal Installation (recommended)"
  Pop $InstallTypeRadioNormal

  ${NSD_CreateLabel} 44u 49u -44u 20u "Installs to your system with Start Menu shortcuts, uninstaller, and auto-update support."
  Pop $0

  ${NSD_CreateRadioButton} 30u 75u -30u 12u "Portable Installation"
  Pop $InstallTypeRadioPortable

  ${NSD_CreateLabel} 44u 89u -44u 20u "Self-contained folder with no registry changes, shortcuts, or uninstaller. Data stored next to the app."
  Pop $0

  ; Pre-select based on current state
  ${If} $PortableMode = 1
    ${NSD_Check} $InstallTypeRadioPortable
  ${Else}
    ${NSD_Check} $InstallTypeRadioNormal
  ${EndIf}

  nsDialogs::Show
FunctionEnd

Function PageLeaveInstallType
  ${NSD_GetState} $InstallTypeRadioPortable $0
  ${If} $0 = ${BST_CHECKED}
    StrCpy $PortableMode 1
    ; --- PORTABLE MODE --- Switch default directory to Desktop\Yap for portable
    ${If} $INSTDIR == "${PLACEHOLDER_INSTALL_DIR}"
    ${OrIf} $INSTDIR == "$LOCALAPPDATA\${PRODUCTNAME}"
      StrCpy $INSTDIR "$DESKTOP\${PRODUCTNAME}"
    ${EndIf}
  ${Else}
    StrCpy $PortableMode 0
    ; Restore normal default if user switched back from portable
    ${If} $INSTDIR == "$DESKTOP\${PRODUCTNAME}"
      StrCpy $INSTDIR "$LOCALAPPDATA\${PRODUCTNAME}"
    ${EndIf}
  ${EndIf}
FunctionEnd
; --- END PORTABLE MODE ---

; 5. (was 4) Custom page to ask user if he wants to reinstall/uninstall
;    only if a previous installation was detected
Var ReinstallPageCheck
Page custom PageReinstall PageLeaveReinstall

; Find a previous WiX installation and set $R6 to its uninstall registry key, or to "" if none.
;
; A WiX installer stores the installation info in registry
; using a UUID and so we have to loop through all keys under
; `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall`
; and check if `DisplayName` and `Publisher` keys match ${PRODUCTNAME} and ${MANUFACTURER}
;
; This has a potential issue that there maybe another installation that matches
; our ${PRODUCTNAME} and ${MANUFACTURER} but wasn't installed by our WiX installer,
; however, this should be fine since the user will have to confirm the uninstallation
; and they can chose to abort it if doesn't make sense.
Function FindWixInstall
  StrCpy $R6 ""
  StrCpy $0 0
  wix_loop:
    EnumRegKey $1 HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall" $0
    StrCmp $1 "" wix_loop_done ; Exit loop if there is no more keys to loop on
    IntOp $0 $0 + 1
    ReadRegStr $R0 HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\$1" "DisplayName"
    ReadRegStr $R1 HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\$1" "Publisher"
    StrCmp "$R0$R1" "${PRODUCTNAME}${MANUFACTURER}" 0 wix_loop
    ReadRegStr $R0 HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\$1" "UninstallString"
    ${StrCase} $R1 $R0 "L"
    ${StrLoc} $R0 $R1 "msiexec" ">"
    StrCmp $R0 0 0 wix_loop_done
    StrCpy $R6 "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\$1"
  wix_loop_done:
FunctionEnd

Function PageReinstall
  ; --- PORTABLE MODE --- Skip reinstall page for portable installs
  ${If} $PortableMode = 1
    Abort
  ${EndIf}

  ; Uninstall previous WiX installation if exists.
  Call FindWixInstall
  ${If} $R6 != ""
    StrCpy $WixMode 1
    Goto compare_version
  ${EndIf}

  ; Check if there is an existing installation, if not, abort the reinstall page
  ReadRegStr $R0 SHCTX "${UNINSTKEY}" ""
  ReadRegStr $R1 SHCTX "${UNINSTKEY}" "UninstallString"
  ${IfThen} "$R0$R1" == "" ${|} Abort ${|}

  ; Compare this installar version with the existing installation
  ; and modify the messages presented to the user accordingly
  compare_version:
  StrCpy $R4 "$(older)"
  ${If} $WixMode = 1
    ReadRegStr $R0 HKLM "$R6" "DisplayVersion"
  ${Else}
    ReadRegStr $R0 SHCTX "${UNINSTKEY}" "DisplayVersion"
  ${EndIf}
  ${IfThen} $R0 == "" ${|} StrCpy $R4 "$(unknown)" ${|}

  nsis_tauri_utils::SemverCompare "${VERSION}" $R0
  Pop $R0

  ; Read the install choice header through $R5 so a custom language file that only
  ; defines the misspelled `choowHowToInstall` still shows its own text
  ; TODO: remove the `choowHowToInstall` fallback in a future major version
  StrCpy $R5 "$(chooseHowToInstall)"
  ${IfThen} $R5 == "" ${|} StrCpy $R5 "$(choowHowToInstall)" ${|}

  ; Reinstalling the same version
  ${If} $R0 = 0
    StrCpy $R1 "$(alreadyInstalledLong)"
    StrCpy $R2 "$(addOrReinstall)"
    StrCpy $R3 "$(uninstallApp)"
    !insertmacro MUI_HEADER_TEXT "$(alreadyInstalled)" "$(chooseMaintenanceOption)"
  ; Upgrading
  ${ElseIf} $R0 = 1
    StrCpy $R1 "$(olderOrUnknownVersionInstalled)"
    StrCpy $R2 "$(uninstallBeforeInstalling)"
    StrCpy $R3 "$(dontUninstall)"
    !insertmacro MUI_HEADER_TEXT "$(alreadyInstalled)" "$R5"
  ; Downgrading
  ${ElseIf} $R0 = -1
    StrCpy $R1 "$(newerVersionInstalled)"
    StrCpy $R2 "$(uninstallBeforeInstalling)"
    !if "${ALLOWDOWNGRADES}" == "true"
      StrCpy $R3 "$(dontUninstall)"
    !else
      StrCpy $R3 "$(dontUninstallDowngrade)"
    !endif
    !insertmacro MUI_HEADER_TEXT "$(alreadyInstalled)" "$R5"
  ${Else}
    Abort
  ${EndIf}

  ; Skip showing the page if passive
  ;
  ; Note that we don't call this earlier at the beginning
  ; of this function because we need to populate some variables
  ; related to current installed version if detected and whether
  ; we are downgrading or not.
  ${If} $PassiveMode = 1
    Call PageLeaveReinstall
  ${Else}
    nsDialogs::Create 1018
    Pop $R4
    ${IfThen} $(^RTL) = 1 ${|} nsDialogs::SetRTL $(^RTL) ${|}

    ${NSD_CreateLabel} 0 0 100% 24u $R1
    Pop $R1

    ${NSD_CreateRadioButton} 30u 50u -30u 8u $R2
    Pop $R2
    ${NSD_OnClick} $R2 PageReinstallUpdateSelection

    ${NSD_CreateRadioButton} 30u 70u -30u 8u $R3
    Pop $R3
    ; Disable this radio button if downgrading and downgrades are disabled
    !if "${ALLOWDOWNGRADES}" == "false"
      ${IfThen} $R0 = -1 ${|} EnableWindow $R3 0 ${|}
    !endif
    ${NSD_OnClick} $R3 PageReinstallUpdateSelection

    ; Check the first radio button if this the first time
    ; we enter this page or if the second button wasn't
    ; selected the last time we were on this page
    ${If} $ReinstallPageCheck <> 2
      SendMessage $R2 ${BM_SETCHECK} ${BST_CHECKED} 0
    ${Else}
      SendMessage $R3 ${BM_SETCHECK} ${BST_CHECKED} 0
    ${EndIf}

    ${NSD_SetFocus} $R2
    nsDialogs::Show
  ${EndIf}
FunctionEnd
Function PageReinstallUpdateSelection
  ${NSD_GetState} $R2 $R1
  ${If} $R1 == ${BST_CHECKED}
    StrCpy $ReinstallPageCheck 1
  ${Else}
    StrCpy $ReinstallPageCheck 2
  ${EndIf}
FunctionEnd
Function PageLeaveReinstall
  ${NSD_GetState} $R2 $R1

  ; If migrating from Wix, always uninstall
  ${If} $WixMode = 1
    Goto reinst_uninstall
  ${EndIf}

  ; In update mode, always proceeds without uninstalling
  ${If} $UpdateMode = 1
    Goto reinst_done
  ${EndIf}

  ; $R0 holds whether same(0)/upgrading(1)/downgrading(-1) version
  ; $R1 holds the radio buttons state:
  ;   1 => first choice was selected
  ;   0 => second choice was selected
  ${If} $R0 = 0 ; Same version, proceed
    ${If} $R1 = 1              ; User chose to add/reinstall
      Goto reinst_done
    ${Else}                    ; User chose to uninstall
      Goto reinst_uninstall
    ${EndIf}
  ${ElseIf} $R0 = 1 ; Upgrading
    ${If} $R1 = 1              ; User chose to uninstall
      Goto reinst_uninstall
    ${Else}
      Goto reinst_done         ; User chose NOT to uninstall
    ${EndIf}
  ${ElseIf} $R0 = -1 ; Downgrading
    ${If} $R1 = 1              ; User chose to uninstall
      Goto reinst_uninstall
    ${Else}
      Goto reinst_done         ; User chose NOT to uninstall
    ${EndIf}
  ${EndIf}

  reinst_uninstall:
    HideWindow
    ClearErrors

    ${If} $WixMode = 1
      ReadRegStr $R1 HKLM "$R6" "UninstallString"
      ExecWait '$R1' $0
    ${Else}
      Call ReadPreviousInstallDir
      ReadRegStr $R1 SHCTX "${UNINSTKEY}" "UninstallString"
      ${IfThen} $UpdateMode = 1 ${|} StrCpy $R1 "$R1 /UPDATE" ${|} ; append /UPDATE
      ${IfThen} $PassiveMode = 1 ${|} StrCpy $R1 "$R1 /P" ${|} ; append /P
      StrCpy $R1 "$R1 _?=$4" ; append uninstall directory
      ExecWait '$R1' $0
    ${EndIf}

    BringToFront

    ${IfThen} ${Errors} ${|} StrCpy $0 2 ${|} ; ExecWait failed, set fake exit code

    ${If} $0 <> 0
    ${OrIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
      ; User cancelled wix uninstaller? return to select un/reinstall page
      ${If} $WixMode = 1
      ${AndIf} $0 = 1602
        Abort
      ${EndIf}

      ; User cancelled NSIS uninstaller? return to select un/reinstall page
      ${If} $0 = 1
        Abort
      ${EndIf}

      ; Other errors? show generic error message and return to select un/reinstall page
      MessageBox MB_ICONEXCLAMATION "$(unableToUninstall)"
      Abort
    ${EndIf}

    ; The NSIS uninstaller was run in place (`_?=`), so it cannot delete itself
    ; and the install directory, clean them up here once the uninstall succeeded
    ; https://nsis.sourceforge.io/Docs/Chapter3.html#:~:text=path%20contains%20spaces.-,3.2.3%20Examples,-installer.exe%20/NCRC
    ${If} $WixMode = 0
    ${AndIf} $4 != ""
      Delete "$4\uninstall.exe"
      RMDir "$4"
    ${EndIf}
  reinst_done:
FunctionEnd

; 5. Choose install directory page
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
!insertmacro MUI_PAGE_DIRECTORY

; 6. Start menu shortcut page
Var AppStartMenuFolder
!if "${STARTMENUFOLDER}" != ""
  ; --- PORTABLE MODE --- Also skip start menu page for portable installs
  !define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassiveOrPortable
  !define MUI_STARTMENUPAGE_DEFAULTFOLDER "${STARTMENUFOLDER}"
!else
  !define MUI_PAGE_CUSTOMFUNCTION_PRE Skip
!endif
!insertmacro MUI_PAGE_STARTMENU Application $AppStartMenuFolder

; 7. Installation page
!insertmacro MUI_PAGE_INSTFILES

; 8. Finish page
;
; Don't auto jump to finish page after installation page,
; because the installation page has useful info that can be used debug any issues with the installer.
!define MUI_FINISHPAGE_NOAUTOCLOSE
; Use show readme button in the finish page as a button create a desktop shortcut
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(createDesktop)"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION CreateOrUpdateDesktopShortcut
; Show run app after installation.
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_FUNCTION RunMainBinary
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
!insertmacro MUI_PAGE_FINISH

Function RunMainBinary
  nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
FunctionEnd

; Uninstaller Pages
; 1. Confirm uninstall page
Var DeleteAppDataCheckbox
Var DeleteAppDataCheckboxState
!define /ifndef WS_EX_LAYOUTRTL         0x00400000
!define MUI_PAGE_CUSTOMFUNCTION_SHOW un.ConfirmShow
Function un.ConfirmShow ; Add add a `Delete app data` check box
  ; $1 inner dialog HWND
  ; $2 window DPI
  ; $3 style
  ; $4 x
  ; $5 y
  ; $6 width
  ; $7 height
  FindWindow $1 "#32770" "" $HWNDPARENT ; Find inner dialog
  System::Call "user32::GetDpiForWindow(p r1) i .r2"
  ${If} $(^RTL) = 1
    StrCpy $3 "${__NSD_CheckBox_EXSTYLE} | ${WS_EX_LAYOUTRTL}"
    IntOp $4 50 * $2
  ${Else}
    StrCpy $3 "${__NSD_CheckBox_EXSTYLE}"
    IntOp $4 0 * $2
  ${EndIf}
  IntOp $5 100 * $2
  IntOp $6 400 * $2
  IntOp $7 25 * $2
  IntOp $4 $4 / 96
  IntOp $5 $5 / 96
  IntOp $6 $6 / 96
  IntOp $7 $7 / 96
  System::Call 'user32::CreateWindowEx(i r3, w "${__NSD_CheckBox_CLASS}", w "$(deleteAppData)", i ${__NSD_CheckBox_STYLE}, i r4, i r5, i r6, i r7, p r1, i0, i0, i0) i .s'
  Pop $DeleteAppDataCheckbox
  SendMessage $HWNDPARENT ${WM_GETFONT} 0 0 $1
  SendMessage $DeleteAppDataCheckbox ${WM_SETFONT} $1 1
FunctionEnd
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE un.ConfirmLeave
Function un.ConfirmLeave
  SendMessage $DeleteAppDataCheckbox ${BM_GETCHECK} 0 0 $DeleteAppDataCheckboxState
FunctionEnd
!define MUI_PAGE_CUSTOMFUNCTION_PRE un.SkipIfPassive
!insertmacro MUI_UNPAGE_CONFIRM

; 2. Uninstalling Page
!insertmacro MUI_UNPAGE_INSTFILES

;Languages
; PageReinstall reads the misspelled `choowHowToInstall` as a fallback, and makensis warns
; about a language string that is read but never set, so default it to an empty string for
; every language. This runs before the language files are included, so a custom language
; file that only defines the old spelling overrides the default and the fallback shows its
; text. `0` as the language id means the language inserted right above.
; TODO: remove the `choowHowToInstall` fallback in a future major version
{{#each languages}}
!insertmacro MUI_LANGUAGE "{{this}}"
LangString choowHowToInstall 0 ""
{{/each}}
!insertmacro MUI_RESERVEFILE_LANGDLL
{{#each language_files}}
  !include "{{this}}"
{{/each}}

Function .onInit
  ${GetOptions} $CMDLINE "/P" $PassiveMode
  ${IfNot} ${Errors}
    StrCpy $PassiveMode 1
  ${EndIf}

  ${GetOptions} $CMDLINE "/NS" $NoShortcutMode
  ${IfNot} ${Errors}
    StrCpy $NoShortcutMode 1
  ${EndIf}

  ${GetOptions} $CMDLINE "/UPDATE" $UpdateMode
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}

  ; --- PORTABLE MODE --- Parse /PORTABLE flag for silent/passive installs
  ${GetOptions} $CMDLINE "/PORTABLE" $PortableMode
  ${IfNot} ${Errors}
    StrCpy $PortableMode 1
  ${EndIf}

  !if "${DISPLAYLANGUAGESELECTOR}" == "true"
    !insertmacro MUI_LANGDLL_DISPLAY
  !endif

  !insertmacro SetContext

  ${If} $INSTDIR == "${PLACEHOLDER_INSTALL_DIR}"
    ; Set default install location
    !if "${INSTALLMODE}" == "perMachine"
      ${If} ${RunningX64}
        !if "${ARCH}" == "x64"
          StrCpy $INSTDIR "$PROGRAMFILES64\${PRODUCTNAME}"
        !else if "${ARCH}" == "arm64"
          StrCpy $INSTDIR "$PROGRAMFILES64\${PRODUCTNAME}"
        !else
          StrCpy $INSTDIR "$PROGRAMFILES\${PRODUCTNAME}"
        !endif
      ${Else}
        StrCpy $INSTDIR "$PROGRAMFILES\${PRODUCTNAME}"
      ${EndIf}
    !else if "${INSTALLMODE}" == "currentUser"
      StrCpy $INSTDIR "$LOCALAPPDATA\${PRODUCTNAME}"
    !endif

    ; --- PORTABLE MODE --- Override default dir for silent/passive portable installs
    ${If} $PortableMode = 1
      StrCpy $INSTDIR "$DESKTOP\${PRODUCTNAME}"
    ${Else}
      Call RestorePreviousInstallLocation
    ${EndIf}
  ${EndIf}


  ; --- PORTABLE MODE --- Auto-detect portable mode during updates so an updater
  ; run that re-launches the installer keeps the portable layout instead of
  ; silently converting it to a normal install.
  ${If} $PortableMode <> 1
  ${AndIf} $UpdateMode = 1
  ${AndIf} ${FileExists} "$INSTDIR\portable"
    FileOpen $1 "$INSTDIR\portable" r
    FileRead $1 $2
    FileClose $1
    ${If} $2 == "Yap Portable Mode"
      StrCpy $PortableMode 1
    ${EndIf}
  ${EndIf}

  !if "${INSTALLMODE}" == "both"
    !insertmacro MULTIUSER_INIT
  !endif

  ; Abort downgrades if they are disabled, in the modes that skip the reinstall page choice:
  ; silent, passive and update
  !if "${ALLOWDOWNGRADES}" == "false"
  ${If} ${Silent}
  ${OrIf} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    ; Compare with the same installation the reinstall page would: a WiX one first
    Call FindWixInstall
    ${If} $R6 != ""
      ReadRegStr $R0 HKLM "$R6" "DisplayVersion"
    ${Else}
      ReadRegStr $R0 SHCTX "${UNINSTKEY}" "DisplayVersion"
    ${EndIf}
    nsis_tauri_utils::SemverCompare "${VERSION}" $R0
    Pop $R0
    ; If downgrading
    ${If} $R0 = -1
      ${If} ${Silent}
        System::Call 'kernel32::AttachConsole(i -1)i.r0'
        ${If} $0 <> 0
          System::Call 'kernel32::GetStdHandle(i -11)i.r0'
          System::call 'kernel32::SetConsoleTextAttribute(i r0, i 0x0004)' ; set red color
          FileWrite $0 "$(silentDowngrades)"
        ${EndIf}
      ${Else}
        MessageBox MB_ICONSTOP "$(silentDowngrades)"
      ${EndIf}
      Abort
    ${EndIf}
  ${EndIf}
  !endif
FunctionEnd

Section WebView2
  ; Check if Webview2 is already installed and skip this section
  ${If} ${RunningX64}
    ReadRegStr $4 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${WEBVIEW2APPGUID}" "pv"
  ${Else}
    ReadRegStr $4 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\${WEBVIEW2APPGUID}" "pv"
  ${EndIf}
  ${If} $4 == ""
    ReadRegStr $4 HKCU "SOFTWARE\Microsoft\EdgeUpdate\Clients\${WEBVIEW2APPGUID}" "pv"
  ${EndIf}

  ${If} $4 == ""
    ; Webview2 installation
    ;
    ; Skip if updating
    ${If} $UpdateMode <> 1
      !if "${INSTALLWEBVIEW2MODE}" == "downloadBootstrapper"
        Delete "$TEMP\MicrosoftEdgeWebview2Setup.exe"
        DetailPrint "$(webview2Downloading)"
        NSISdl::download "https://go.microsoft.com/fwlink/p/?LinkId=2124703" "$TEMP\MicrosoftEdgeWebview2Setup.exe"
        Pop $0
        ${If} $0 == "success"
          DetailPrint "$(webview2DownloadSuccess)"
        ${Else}
          DetailPrint "$(webview2DownloadError)"
          Abort "$(webview2AbortError)"
        ${EndIf}
        StrCpy $6 "$TEMP\MicrosoftEdgeWebview2Setup.exe"
        Goto install_webview2
      !endif

      !if "${INSTALLWEBVIEW2MODE}" == "embedBootstrapper"
        Delete "$TEMP\MicrosoftEdgeWebview2Setup.exe"
        File "/oname=$TEMP\MicrosoftEdgeWebview2Setup.exe" "${WEBVIEW2BOOTSTRAPPERPATH}"
        DetailPrint "$(installingWebview2)"
        StrCpy $6 "$TEMP\MicrosoftEdgeWebview2Setup.exe"
        Goto install_webview2
      !endif

      !if "${INSTALLWEBVIEW2MODE}" == "offlineInstaller"
        Delete "$TEMP\MicrosoftEdgeWebView2RuntimeInstaller.exe"
        File "/oname=$TEMP\MicrosoftEdgeWebView2RuntimeInstaller.exe" "${WEBVIEW2INSTALLERPATH}"
        DetailPrint "$(installingWebview2)"
        StrCpy $6 "$TEMP\MicrosoftEdgeWebView2RuntimeInstaller.exe"
        Goto install_webview2
      !endif

      Goto webview2_done

      install_webview2:
        DetailPrint "$(installingWebview2)"
        ; $6 holds the path to the webview2 installer
        ExecWait "$6 ${WEBVIEW2INSTALLERARGS} /install" $1
        ${If} $1 = 0
          DetailPrint "$(webview2InstallSuccess)"
        ${Else}
          DetailPrint "$(webview2InstallError)"
          Abort "$(webview2AbortError)"
        ${EndIf}
      webview2_done:
    ${EndIf}
  ${Else}
    !if "${MINIMUMWEBVIEW2VERSION}" != ""
      ${VersionCompare} "${MINIMUMWEBVIEW2VERSION}" "$4" $R0
      ${If} $R0 = 1
        update_webview:
          DetailPrint "$(installingWebview2)"
          ${If} ${RunningX64}
            ReadRegStr $R1 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate" "path"
          ${Else}
            ReadRegStr $R1 HKLM "SOFTWARE\Microsoft\EdgeUpdate" "path"
          ${EndIf}
          ${If} $R1 == ""
            ReadRegStr $R1 HKCU "SOFTWARE\Microsoft\EdgeUpdate" "path"
          ${EndIf}
          ${If} $R1 != ""
            ; Chromium updater docs: https://source.chromium.org/chromium/chromium/src/+/main:docs/updater/user_manual.md
            ; Modified from "HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView\ModifyPath"
            ExecWait `"$R1" /install appguid=${WEBVIEW2APPGUID}&needsadmin=true` $1
            ${If} $1 = 0
              DetailPrint "$(webview2InstallSuccess)"
            ${Else}
              MessageBox MB_ICONEXCLAMATION|MB_ABORTRETRYIGNORE "$(webview2InstallError)" IDIGNORE ignore IDRETRY update_webview
              Quit
              ignore:
            ${EndIf}
          ${EndIf}
      ${EndIf}
    !endif
  ${EndIf}
SectionEnd

; --- YAP: NOTHING IN THE WAY --- An update never stops at "Failed to kill
; Yap" (10 and 25 Dec 2026). Upstream's CheckIfAppIsRunning asks Windows'
; Restart Manager once and gives up if anything still runs yap.exe: an old
; Yap still exiting, one opened again a moment later, a `yap.exe mcp` an AI
; app starts again as soon as it's ended. Here: Restart Manager is asked
; again, a second apart, for up to 8 s; then, if something still runs it,
; yap.exe is renamed out of the way (Windows lets a running exe be renamed,
; never overwritten) to yap.old.exe, what runs it goes on from there until
; it ends, and the new Yap ends it and deletes the file as it starts
; (shell/procs.rs `end_superseded`). Only Section Install uses this; the
; uninstaller keeps upstream's check.
!define /ifndef ERROR_MORE_DATA 234
Function YapCloseRunning ; $0 = 0 when nothing runs yap.exe any more
  StrCpy $0 1
  !insertmacro RestartManager_StartSession $R0
  ${If} $R0 != ""
    !insertmacro RestartManager_RegisterFile $R0 "$INSTDIR\${MAINBINARYNAME}.exe"
    ${If} $0 = 0
      System::Call 'RSTRTMGR::RmGetList(p R0, *i .r1, *i .r2, p 0, *i .r3) i .r0'
      ; ERROR_SUCCESS: nothing runs it; ERROR_MORE_DATA: something does
      ${If} $0 = ${ERROR_MORE_DATA}
        System::Call 'RSTRTMGR::RmShutdown(p R0, i ${RmForceShutdown}, p 0) i .r0'
      ${EndIf}
    ${Else}
      StrCpy $0 1
    ${EndIf}
    !insertmacro RestartManager_EndSession $R0
  ${EndIf}
FunctionEnd

Function YapClearTheWay
  ${IfNot} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    Return
  ${EndIf}
  StrCpy $R8 0
  yap_clear_try:
    Call YapCloseRunning
    ${If} $0 = 0
      Sleep 300 ; Restart Manager's end, let the process go
      Return
    ${EndIf}
    IntOp $R8 $R8 + 1
    ${If} $R8 < 8
      DetailPrint "Waiting for ${PRODUCTNAME} to close..."
      Sleep 1000
      Goto yap_clear_try
    ${EndIf}
  ; Still running it: step round it.
  DetailPrint "${PRODUCTNAME} is still running: moving the old version aside"
  Delete "$INSTDIR\${MAINBINARYNAME}.old.exe"
  ClearErrors
  Rename "$INSTDIR\${MAINBINARYNAME}.exe" "$INSTDIR\${MAINBINARYNAME}.old.exe"
  ${If} ${Errors}
    ; An earlier yap.old.exe still running too: a name of its own.
    System::Call 'kernel32::GetTickCount() i .r1'
    ClearErrors
    Rename "$INSTDIR\${MAINBINARYNAME}.exe" "$INSTDIR\${MAINBINARYNAME}.old-$1.exe"
    ${If} ${Errors}
      ; (Not $(failedToKillApp): its product-name placeholder would be the template's.)
      Abort "${PRODUCTNAME} is still running and couldn't be moved aside. Close it, then run the update again."
    ${EndIf}
  ${EndIf}
FunctionEnd
; --- END YAP: NOTHING IN THE WAY ---

Section Install
  SetOutPath $INSTDIR

  !ifmacrodef NSIS_HOOK_PREINSTALL
    !insertmacro NSIS_HOOK_PREINSTALL
  !endif

  ; --- YAP: NOTHING IN THE WAY --- (upstream: CheckIfAppIsRunning)
  Call YapClearTheWay

  ; Copy main executable
  File "${MAINBINARYSRCPATH}"

  ; Copy resources
  {{#each resources_dirs}}
    CreateDirectory "$INSTDIR\\{{this}}"
  {{/each}}
  {{#each resources}}
    File /a "/oname={{this.[1]}}" "{{no-escape @key}}"
  {{/each}}

  ; Copy external binaries
  {{#each binaries}}
    File /a "/oname={{this}}" "{{no-escape @key}}"
  {{/each}}

  ; --- PORTABLE MODE --- Skip file associations and deep links for portable installs
  ${If} $PortableMode <> 1
    ; --- YAP: FILE ASSOCIATIONS --- Yap is offered for its file types (.md,
    ; .markdown: tauri.conf.json's bundle.fileAssociations), never made their
    ; default. Upstream's APP_ASSOCIATE writes `.ext`'s own default value, which
    ; takes the type over from whatever opened it before wherever the person
    ; never chose one (and backs the old value up beside it); Windows' rules for
    ; a well-behaved app are to add a ProgID to the type's OpenWithProgids and
    ; to register its Capabilities, so it shows in "Open with" and on its own
    ; Default apps page, and to let the person pick it there
    ; (Settings → General → "Open Markdown files with Yap" opens that page,
    ; ms-settings:defaultapps?registeredAppUser=${PRODUCTNAME}).
    ;   Software\Classes\${PRODUCTNAME}.<ext>     the ProgID: its name, icon, open command
    ;   Software\Classes\.<ext>\OpenWithProgids   ${PRODUCTNAME}.<ext> ("Open with")
    ;   Software\Classes\Applications\<exe>       its SupportedTypes, for "Choose another app"
    ;   ${MANUPRODUCTKEY}\Capabilities             FileAssociations .<ext> → the ProgID
    ;   Software\RegisteredApplications           ${PRODUCTNAME} → those Capabilities
    ; Removed by the uninstaller (below), only where they still point at this install.
    {{#if file_associations}}
      WriteRegStr SHCTX "${MANUPRODUCTKEY}\Capabilities" "ApplicationName" "${PRODUCTNAME}"
      WriteRegStr SHCTX "${MANUPRODUCTKEY}\Capabilities" "ApplicationDescription" "Local voice dictation, meeting notes and an AI assistant"
      WriteRegStr SHCTX "${MANUPRODUCTKEY}\Capabilities" "ApplicationIcon" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0"
      WriteRegStr SHCTX "Software\RegisteredApplications" "${PRODUCTNAME}" "${MANUPRODUCTKEY}\Capabilities"
      WriteRegStr SHCTX "Software\Classes\Applications\${MAINBINARYNAME}.exe" "FriendlyAppName" "${PRODUCTNAME}"
      WriteRegStr SHCTX "Software\Classes\Applications\${MAINBINARYNAME}.exe\DefaultIcon" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0"
      WriteRegStr SHCTX "Software\Classes\Applications\${MAINBINARYNAME}.exe\shell\open\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
    {{/if}}
    {{#each file_associations as |association| ~}}
      {{#each association.ext as |ext| ~}}
        WriteRegStr SHCTX "Software\Classes\${PRODUCTNAME}.{{ext}}" "" "{{association-description association.description ext}}"
        WriteRegStr SHCTX "Software\Classes\${PRODUCTNAME}.{{ext}}" "FriendlyTypeName" "{{association-description association.description ext}}"
        WriteRegStr SHCTX "Software\Classes\${PRODUCTNAME}.{{ext}}\DefaultIcon" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0"
        WriteRegStr SHCTX "Software\Classes\${PRODUCTNAME}.{{ext}}\shell" "" "open"
        WriteRegStr SHCTX "Software\Classes\${PRODUCTNAME}.{{ext}}\shell\open" "" "Open with ${PRODUCTNAME}"
        WriteRegStr SHCTX "Software\Classes\${PRODUCTNAME}.{{ext}}\shell\open\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
        WriteRegStr SHCTX "Software\Classes\.{{ext}}\OpenWithProgids" "${PRODUCTNAME}.{{ext}}" ""
        WriteRegStr SHCTX "Software\Classes\Applications\${MAINBINARYNAME}.exe\SupportedTypes" ".{{ext}}" ""
        WriteRegStr SHCTX "${MANUPRODUCTKEY}\Capabilities\FileAssociations" ".{{ext}}" "${PRODUCTNAME}.{{ext}}"
      {{/each}}
    {{/each}}
    {{#if file_associations}}
      ; Explorer reads the new choices now, not at the next sign-in.
      !insertmacro UPDATEFILEASSOC
    {{/if}}
    ; --- END YAP: FILE ASSOCIATIONS ---

    ; Register deep links
    {{#each deep_link_protocols as |protocol| ~}}
      WriteRegStr SHCTX "Software\Classes\\{{protocol}}" "URL Protocol" ""
      WriteRegStr SHCTX "Software\Classes\\{{protocol}}" "" "URL:${BUNDLEID} protocol"
      WriteRegStr SHCTX "Software\Classes\\{{protocol}}\DefaultIcon" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0"
      WriteRegStr SHCTX "Software\Classes\\{{protocol}}\shell\open\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
    {{/each}}
  ${EndIf}

  ; --- PORTABLE MODE --- Create portable marker and Data directory
  ${If} $PortableMode = 1
    FileOpen $0 "$INSTDIR\portable" w
    FileWrite $0 "Yap Portable Mode"
    FileClose $0
    CreateDirectory "$INSTDIR\Data"
    DetailPrint "Portable mode: created marker file and Data directory."
  ${EndIf}

  ; --- PORTABLE MODE --- Skip uninstaller, registry, and shortcuts for portable installs
  ${If} $PortableMode <> 1
    ; Create uninstaller
    WriteUninstaller "$INSTDIR\uninstall.exe"

    ; Save $INSTDIR in registry for future installations
    WriteRegStr SHCTX "${MANUPRODUCTKEY}" "" $INSTDIR

    !if "${INSTALLMODE}" == "both"
      ; Save install mode to be selected by default for the next installation such as updating
      ; or when uninstalling
      WriteRegStr SHCTX "${UNINSTKEY}" $MultiUser.InstallMode 1
    !endif

    ; Remove old main binary if it doesn't match new main binary name
    ReadRegStr $OldMainBinaryName SHCTX "${UNINSTKEY}" "MainBinaryName"
    ${If} $OldMainBinaryName != ""
    ${AndIf} $OldMainBinaryName != "${MAINBINARYNAME}.exe"
      Delete "$INSTDIR\$OldMainBinaryName"
    ${EndIf}

    ; Save current MAINBINARYNAME for future updates
    WriteRegStr SHCTX "${UNINSTKEY}" "MainBinaryName" "${MAINBINARYNAME}.exe"

    ; Registry information for add/remove programs
    WriteRegStr SHCTX "${UNINSTKEY}" "DisplayName" "${PRODUCTNAME}"
    WriteRegStr SHCTX "${UNINSTKEY}" "DisplayIcon" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\""
    WriteRegStr SHCTX "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr SHCTX "${UNINSTKEY}" "Publisher" "${MANUFACTURER}"
    WriteRegStr SHCTX "${UNINSTKEY}" "InstallLocation" "$\"$INSTDIR$\""
    WriteRegStr SHCTX "${UNINSTKEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
    WriteRegDWORD SHCTX "${UNINSTKEY}" "NoModify" "1"
    WriteRegDWORD SHCTX "${UNINSTKEY}" "NoRepair" "1"

    ${GetSize} "$INSTDIR" "/M=uninstall.exe /S=0K /G=0" $0 $1 $2
    IntOp $0 $0 + ${ESTIMATEDSIZE}
    IntFmt $0 "0x%08X" $0
    WriteRegDWORD SHCTX "${UNINSTKEY}" "EstimatedSize" "$0"

    !if "${HOMEPAGE}" != ""
      WriteRegStr SHCTX "${UNINSTKEY}" "URLInfoAbout" "${HOMEPAGE}"
      WriteRegStr SHCTX "${UNINSTKEY}" "URLUpdateInfo" "${HOMEPAGE}"
      WriteRegStr SHCTX "${UNINSTKEY}" "HelpLink" "${HOMEPAGE}"
    !endif

    ; Create start menu shortcut
    !insertmacro MUI_STARTMENU_WRITE_BEGIN Application
      Call CreateOrUpdateStartMenuShortcut
    !insertmacro MUI_STARTMENU_WRITE_END

    ; Create desktop shortcut for silent and passive installers
    ; because finish page will be skipped
    ${If} $PassiveMode = 1
    ${OrIf} ${Silent}
      Call CreateOrUpdateDesktopShortcut
    ${EndIf}
  ${EndIf} ; --- END PORTABLE MODE guard ---

  !ifmacrodef NSIS_HOOK_POSTINSTALL
    !insertmacro NSIS_HOOK_POSTINSTALL
  !endif

  ; Auto close this page for passive mode
  ${If} $PassiveMode = 1
    SetAutoClose true
  ${EndIf}
SectionEnd

Function .onInstSuccess
  ; Check for `/R` flag only in silent and passive installers because
  ; GUI installer has a toggle for the user to (re)start the app
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    ${GetOptions} $CMDLINE "/R" $R0
    ${IfNot} ${Errors}
      ${GetOptions} $CMDLINE "/ARGS" $R0
      nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" "$R0"
    ${EndIf}
  ${EndIf}
FunctionEnd

Function un.onInit
  !insertmacro SetContext

  !if "${INSTALLMODE}" == "both"
    !insertmacro MULTIUSER_UNINIT
  !endif

  !insertmacro MUI_UNGETLANGUAGE

  ${GetOptions} $CMDLINE "/P" $PassiveMode
  ${IfNot} ${Errors}
    StrCpy $PassiveMode 1
  ${EndIf}

  ${GetOptions} $CMDLINE "/UPDATE" $UpdateMode
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}
FunctionEnd

Section Uninstall

  !ifmacrodef NSIS_HOOK_PREUNINSTALL
    !insertmacro NSIS_HOOK_PREUNINSTALL
  !endif

  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"

  ; Delete the app directory and its content from disk
  ; Copy main executable
  Delete "$INSTDIR\${MAINBINARYNAME}.exe"
  ; --- YAP: NOTHING IN THE WAY --- an old version an update moved aside
  Delete "$INSTDIR\${MAINBINARYNAME}.old*.exe"

  ; Delete resources
  {{#each resources}}
    Delete "$INSTDIR\\{{this.[1]}}"
  {{/each}}

  ; Delete external binaries
  {{#each binaries}}
    Delete "$INSTDIR\\{{this}}"
  {{/each}}

  ; --- YAP: FILE ASSOCIATIONS --- What the install wrote (above), each part
  ; only while it still points at this install's exe; never the type's own
  ; default (Yap never wrote it) nor the person's choice in Default apps
  ; (Windows' UserChoice: a ProgID gone leaves Windows asking again). Left
  ; alone on an update, which writes them again: Windows keeps the choice.
  ${If} $UpdateMode <> 1
    {{#each file_associations as |association| ~}}
      {{#each association.ext as |ext| ~}}
        ReadRegStr $R7 SHCTX "Software\Classes\${PRODUCTNAME}.{{ext}}\shell\open\command" ""
        ${If} $R7 == "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
          DeleteRegValue SHCTX "Software\Classes\.{{ext}}\OpenWithProgids" "${PRODUCTNAME}.{{ext}}"
          DeleteRegKey SHCTX "Software\Classes\${PRODUCTNAME}.{{ext}}"
        ${EndIf}
      {{/each}}
    {{/each}}
    {{#if file_associations}}
      ReadRegStr $R7 SHCTX "Software\Classes\Applications\${MAINBINARYNAME}.exe\shell\open\command" ""
      ${If} $R7 == "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
        DeleteRegKey SHCTX "Software\Classes\Applications\${MAINBINARYNAME}.exe"
      ${EndIf}
      ReadRegStr $R7 SHCTX "${MANUPRODUCTKEY}\Capabilities" "ApplicationIcon"
      ${If} $R7 == "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0"
        DeleteRegKey SHCTX "${MANUPRODUCTKEY}\Capabilities"
        ReadRegStr $R7 SHCTX "Software\RegisteredApplications" "${PRODUCTNAME}"
        ${If} $R7 == "${MANUPRODUCTKEY}\Capabilities"
          DeleteRegValue SHCTX "Software\RegisteredApplications" "${PRODUCTNAME}"
        ${EndIf}
      ${EndIf}
      !insertmacro UPDATEFILEASSOC
    {{/if}}
  ${EndIf}
  ; --- END YAP: FILE ASSOCIATIONS ---

  ; Delete deep links
  {{#each deep_link_protocols as |protocol| ~}}
    ReadRegStr $R7 SHCTX "Software\Classes\\{{protocol}}\shell\open\command" ""
    ${If} $R7 == "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
      DeleteRegKey SHCTX "Software\Classes\\{{protocol}}"
    ${EndIf}
  {{/each}}


  ; Delete uninstaller
  Delete "$INSTDIR\uninstall.exe"

  {{#each resources_ancestors}}
  RMDir /REBOOTOK "$INSTDIR\\{{this}}"
  {{/each}}
  RMDir "$INSTDIR"

  ; Remove shortcuts if not updating
  ${If} $UpdateMode <> 1
    !insertmacro DeleteAppUserModelId

    ; Remove start menu shortcut
    !insertmacro MUI_STARTMENU_GETFOLDER Application $AppStartMenuFolder
    !insertmacro IsShortcutTarget "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    Pop $0
    ${If} $0 = 1
      !insertmacro UnpinShortcut "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk"
      Delete "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk"
      RMDir "$SMPROGRAMS\$AppStartMenuFolder"
    ${EndIf}
    !insertmacro IsShortcutTarget "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    Pop $0
    ${If} $0 = 1
      !insertmacro UnpinShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk"
      Delete "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    ${EndIf}

    ; Remove desktop shortcuts
    !insertmacro IsShortcutTarget "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    Pop $0
    ${If} $0 = 1
      !insertmacro UnpinShortcut "$DESKTOP\${PRODUCTNAME}.lnk"
      Delete "$DESKTOP\${PRODUCTNAME}.lnk"
    ${EndIf}
  ${EndIf}

  ; Remove registry information for add/remove programs
  !if "${INSTALLMODE}" == "both"
    DeleteRegKey SHCTX "${UNINSTKEY}"
  !else if "${INSTALLMODE}" == "perMachine"
    DeleteRegKey HKLM "${UNINSTKEY}"
  !else
    DeleteRegKey HKCU "${UNINSTKEY}"
  !endif

  ; Removes the Autostart entry for ${PRODUCTNAME} from the HKCU Run key if it exists.
  ; This ensures the program does not launch automatically after uninstallation if it exists.
  ; If it doesn't exist, it does nothing.
  ; We do this when not updating (to preserve the registry value on updates)
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"
  ${EndIf}

  ; Delete app data if the checkbox is selected
  ; and if not updating
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    ; Clear the install location $INSTDIR from registry
    DeleteRegKey SHCTX "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty SHCTX "${MANUKEY}"

    ; Clear the install language from registry
    DeleteRegValue HKCU "${MANUPRODUCTKEY}" "Installer Language"
    DeleteRegKey /ifempty HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"

    SetShellVarContext current
    RmDir /r "$APPDATA\${BUNDLEID}"
    RmDir /r "$LOCALAPPDATA\${BUNDLEID}"

    ; --- YAP DATA --- The bundle-id dirs above only hold Tauri's window-state
    ; file and the WebView2 cache. Yap's real data lives elsewhere (per-user,
    ; hence the `current` context above): config.rs data_dir() = %APPDATA%\yap
    ; (config, history, notes, chats, logs, multi-GB models\ + llm\), and
    ; bridge.rs writes the local-API discovery file to %USERPROFILE%\.yap.
    ; The literal subfolder names + empty checks mean neither path can ever
    ; collapse to $APPDATA / $PROFILE itself or a drive root.
    ; Portable installs keep data in <exe dir>\Data and get no uninstaller, but
    ; an install written over another type's folder leaves this uninstaller
    ; next to a `portable` marker; that folder's app runs portable, so any
    ; %APPDATA%\yap belongs to a different (normal) install: leave it alone.
    ; ~\.yap is shared by every install but only holds a runtime file, the
    ; local API's discovery file: this install's Yap was closed above
    ; (CheckIfAppIsRunning: what runs from $INSTDIR, by Windows' Restart
    ; Manager since Tauri 2.12), and another Yap still running writes it
    ; again when it starts.
    ${If} $APPDATA != ""
    ${AndIfNot} ${FileExists} "$INSTDIR\portable"
      RmDir /r "$APPDATA\yap"
    ${EndIf}
    ${If} $PROFILE != ""
      RmDir /r "$PROFILE\.yap"
    ${EndIf}

    ; --- YAP DATA --- The optional account sign-in isn't a file: auth.rs keeps
    ; it in Windows Credential Manager (per Windows user: the one this
    ; currentUser uninstaller runs as) as a generic credential named
    ; <user>.<service>, "yap-account.com.yap.dictation" for the production
    ; service (dev builds / YAP_AUTH_URL use their own yap-account@<host>
    ; entries; left alone). It goes with %APPDATA%\yap, behind the same
    ; portable guard: ticking "Delete app data" signs this PC out; unticked,
    ; or on any /UPDATE run (never gets here), the sign-in stays, so a
    ; reinstall or update is still signed in. Same call as auth.rs's local
    ; sign-out (CredDeleteW, CRED_TYPE_GENERIC = 1) minus the server revoke:
    ; that session just expires unused. If there's no such credential,
    ; CredDeleteW only returns FALSE (ERROR_NOT_FOUND).
    ${IfNot} ${FileExists} "$INSTDIR\portable"
      System::Call 'advapi32::CredDeleteW(w "yap-account.com.yap.dictation", i 1, i 0) i .r0'
      ${If} $0 <> 0
        DetailPrint "Removed Yap's saved sign-in from Windows Credential Manager"
      ${EndIf}
      ; --- YAP DATA --- The connected calendars' secrets (calendar/vault.rs: a
      ; Google refresh token or a private iCal link), one generic credential per
      ; connection slot, yap-calendar-1 … yap-calendar-8 (vault::SLOTS). They go
      ; with the calendar.json above that names them.
      StrCpy $1 1
      ${Do}
        System::Call 'advapi32::CredDeleteW(w "yap-calendar-$1.com.yap.dictation", i 1, i 0) i .r0'
        ${If} $0 <> 0
          DetailPrint "Removed a connected calendar's key from Windows Credential Manager"
        ${EndIf}
        IntOp $1 $1 + 1
      ${LoopWhile} $1 <= 8
      ; --- YAP DATA --- Sign in with ChatGPT's refresh token
      ; (ai/chatgpt/vault.rs): yap-chatgpt, then yap-chatgpt-2 … -6 when one
      ; credential couldn't hold it (vault::PARTS). It goes with chatgpt.json.
      System::Call 'advapi32::CredDeleteW(w "yap-chatgpt.com.yap.dictation", i 1, i 0) i .r0'
      ${If} $0 <> 0
        DetailPrint "Removed Yap's ChatGPT sign-in from Windows Credential Manager"
      ${EndIf}
      StrCpy $1 2
      ${Do}
        System::Call 'advapi32::CredDeleteW(w "yap-chatgpt-$1.com.yap.dictation", i 1, i 0) i .r0'
        IntOp $1 $1 + 1
      ${LoopWhile} $1 <= 6
      ; --- YAP DATA --- Connectors' secrets (integrations/connectors/vault.rs:
      ; a link's token and headers, a program's secret variables, a
      ; browser sign-in's tokens and a client's secret):
      ; yap-connector-c1-1 … yap-connector-c24-8, connectors c1…c24
      ; (store::MAX) in up to 8 parts each (vault::PARTS). They go with
      ; %APPDATA%\yap's connectors.json, which names them.
      StrCpy $1 1
      ${Do}
        StrCpy $2 1
        ${Do}
          System::Call 'advapi32::CredDeleteW(w "yap-connector-c$1-$2.com.yap.dictation", i 1, i 0) i .r0'
          IntOp $2 $2 + 1
        ${LoopWhile} $2 <= 8
        IntOp $1 $1 + 1
      ${LoopWhile} $1 <= 24
    ${EndIf}
  ${EndIf}

  !ifmacrodef NSIS_HOOK_POSTUNINSTALL
    !insertmacro NSIS_HOOK_POSTUNINSTALL
  !endif

  ; Auto close if passive mode or updating
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    SetAutoClose true
  ${EndIf}
SectionEnd

; --- YAP: PREVIOUS INSTALL DIR --- The folder of the install this one
; replaces, into $4. Tauri keeps it under the publisher's key
; (Software\<publisher>\Yap); an install made while the publisher had another
; name has it only in its uninstall entry (InstallLocation, quoted), so that's
; read next — otherwise an update would land in the default folder beside it.
; The missing publisher key sets the error flag, which PageLeaveReinstall reads
; after running the old uninstaller as "it couldn't run" ("Unable to
; uninstall!", though it did): the flag stays set only when no folder was found.
Function ReadPreviousInstallDir
  ReadRegStr $4 SHCTX "${MANUPRODUCTKEY}" ""
  ${If} $4 == ""
    ReadRegStr $4 SHCTX "${UNINSTKEY}" "InstallLocation"
    Push $0
    StrCpy $0 $4 1
    ${If} $0 == "$\""
      StrCpy $4 $4 "" 1
      StrCpy $4 $4 -1
    ${EndIf}
    Pop $0
  ${EndIf}
  ClearErrors
  ${IfThen} $4 == "" ${|} SetErrors ${|}
FunctionEnd

Function RestorePreviousInstallLocation
  Call ReadPreviousInstallDir
  StrCmp $4 "" +2 0
    StrCpy $INSTDIR $4
FunctionEnd

Function Skip
  Abort
FunctionEnd

Function SkipIfPassive
  ${IfThen} $PassiveMode = 1  ${|} Abort ${|}
FunctionEnd

; --- PORTABLE MODE ---
Function SkipIfPassiveOrPortable
  ${IfThen} $PassiveMode = 1  ${|} Abort ${|}
  ${IfThen} $PortableMode = 1  ${|} Abort ${|}
FunctionEnd
Function un.SkipIfPassive
  ${IfThen} $PassiveMode = 1  ${|} Abort ${|}
FunctionEnd

Function CreateOrUpdateStartMenuShortcut
  ; We used to use product name as MAINBINARYNAME
  ; migrate old shortcuts to target the new MAINBINARYNAME
  StrCpy $R0 0

  !insertmacro IsShortcutTarget "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk" "$INSTDIR\$OldMainBinaryName"
  Pop $0
  ${If} $0 = 1
    !insertmacro SetShortcutTarget "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    StrCpy $R0 1
  ${EndIf}

  !insertmacro IsShortcutTarget "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\$OldMainBinaryName"
  Pop $0
  ${If} $0 = 1
    !insertmacro SetShortcutTarget "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    StrCpy $R0 1
  ${EndIf}

  ${If} $R0 = 1
    Return
  ${EndIf}

  ; Skip creating shortcut if in update mode or no shortcut mode
  ; but always create if migrating from wix
  ${If} $WixMode = 0
    ${If} $UpdateMode = 1
    ${OrIf} $NoShortcutMode = 1
      Return
    ${EndIf}
  ${EndIf}

  !if "${STARTMENUFOLDER}" != ""
    CreateDirectory "$SMPROGRAMS\$AppStartMenuFolder"
    CreateShortcut "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk"
  !else
    CreateShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "$SMPROGRAMS\${PRODUCTNAME}.lnk"
  !endif
FunctionEnd

Function CreateOrUpdateDesktopShortcut
  ; We used to use product name as MAINBINARYNAME
  ; migrate old shortcuts to target the new MAINBINARYNAME
  !insertmacro IsShortcutTarget "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\$OldMainBinaryName"
  Pop $0
  ${If} $0 = 1
    !insertmacro SetShortcutTarget "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    Return
  ${EndIf}

  ; Skip creating shortcut if in update mode or no shortcut mode
  ; but always create if migrating from wix
  ${If} $WixMode = 0
    ${If} $UpdateMode = 1
    ${OrIf} $NoShortcutMode = 1
      Return
    ${EndIf}
  ${EndIf}

  CreateShortcut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
  !insertmacro SetLnkAppUserModelId "$DESKTOP\${PRODUCTNAME}.lnk"
FunctionEnd
