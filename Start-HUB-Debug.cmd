@echo off
setlocal
set "PATHEXT=.COM;.EXE;.BAT;.CMD;%PATHEXT%"
powershell.exe -NoProfile -File "%~dp0scripts/start-debug.ps1" %*
set "HUB_DEBUG_EXIT=%ERRORLEVEL%"
if not "%HUB_DEBUG_EXIT%"=="0" (
  pause
)
exit /b %HUB_DEBUG_EXIT%
