; Windows remembers an app's icon by its path, so after an upgrade the taskbar kept the old one.
; SHCNE_ASSOCCHANGED with SHCNF_FLUSH makes it read the icons again.
!macro NSIS_HOOK_POSTINSTALL
  System::Call 'shell32::SHChangeNotify(i 0x8000000, i 0x1000, p 0, p 0)'
!macroend
