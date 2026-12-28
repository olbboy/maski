; Windows 11 takes an app's taskbar icon from its Start menu shortcut and remembers it. It needs about two
; seconds to notice a new shortcut: opened sooner, the app keeps a blank stand-in icon, and after an upgrade
; the old icon stays. So wait, then have Windows read the icons again (SHCNE_ASSOCCHANGED, SHCNF_FLUSH).
!macro NSIS_HOOK_POSTINSTALL
  Sleep 3000
  System::Call 'shell32::SHChangeNotify(i 0x8000000, i 0x1000, p 0, p 0)'
!macroend
