!macro NSIS_HOOK_POSTINSTALL
  ; Create Desktop Icon Launcher with WebDevDock icon
  CreateShortCut "$DESKTOP\WebDevDock.lnk" "$INSTDIR\webdevdock.exe" "" "$INSTDIR\webdevdock.exe" 0 SW_SHOWNORMAL "" "WebDevDock — Local Nginx & Multi-PHP Control Panel"
  ; Ensure default writable www/ and logs/ folders inside bundled runtime
  CreateDirectory "$INSTDIR\bundle-runtime\windows\www"
  CreateDirectory "$INSTDIR\bundle-runtime\windows\config"
  CreateDirectory "$INSTDIR\bundle-runtime\windows\nginx\logs"
  CreateDirectory "$INSTDIR\bundle-runtime\windows\nginx\temp"
  CreateDirectory "$INSTDIR\bundle-runtime\windows\nginx\conf\sites-enabled"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$DESKTOP\WebDevDock.lnk"
!macroend
