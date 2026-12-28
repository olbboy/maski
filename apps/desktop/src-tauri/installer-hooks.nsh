; Windows 11 takes an app's taskbar icon from its Start menu shortcut and remembers it.

; 1.0.0 had another icon. Rewriting its shortcut keeps the remembered one, a new shortcut does not. Only these
; versions can still show it, and later upgrades leave the shortcut alone in case the user pinned it.
; Known gap: the desktop shortcut still shows the old icon after such an upgrade.
!macro NSIS_HOOK_PREINSTALL
  ReadRegStr $0 SHCTX "${UNINSTKEY}" "DisplayVersion"
  ${If} $0 == "1.0.0"
  ${OrIf} $0 == "1.1.0"
    Delete "$SMPROGRAMS\${PRODUCTNAME}.lnk"
  ${EndIf}
!macroend

; Windows needs about two seconds to notice a new shortcut: opened sooner, the app keeps a blank stand-in icon.
; So wait, then have Windows read the icons again (SHCNE_ASSOCCHANGED, SHCNF_FLUSH).
!macro NSIS_HOOK_POSTINSTALL
  Sleep 3000
  System::Call 'shell32::SHChangeNotify(i 0x8000000, i 0x1000, p 0, p 0)'
!macroend
