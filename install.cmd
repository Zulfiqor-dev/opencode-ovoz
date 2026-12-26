@echo off
rem Installs ovoz.exe for this user. Put ovoz.exe next to this file, or keep it in dist\ovoz-windows-x64.
setlocal
set "TO=%LOCALAPPDATA%\opencode-ovoz\bin"
set "FROM=%~dp0ovoz.exe"
if not exist "%FROM%" set "FROM=%~dp0dist\ovoz-windows-x64\ovoz.exe"
if not exist "%FROM%" (echo ovoz.exe topilmadi / not found & goto :fail)
if not exist "%TO%" mkdir "%TO%"
rem a running copy can't be overwritten, but it can be renamed; it goes on working until OpenCode restarts
if exist "%TO%\ovoz.exe" move /y "%TO%\ovoz.exe" "%TO%\ovoz.old.exe" >nul 2>nul
copy /y "%FROM%" "%TO%\ovoz.exe" >nul || (move /y "%TO%\ovoz.old.exe" "%TO%\ovoz.exe" >nul 2>nul & echo Nusxalab bo'lmadi. OpenCode'ni yopib, qayta urining / Close OpenCode and try again & goto :fail)
del "%TO%\ovoz.old.exe" >nul 2>nul
echo O'rnatildi / Installed: "%TO%\ovoz.exe"
"%TO%\ovoz.exe" doctor
pause
exit /b 0
:fail
pause
exit /b 1
