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
rem the first time: choose the languages and download their models
if not exist "%LOCALAPPDATA%\opencode-ovoz\models" "%TO%\ovoz.exe" setup
"%TO%\ovoz.exe" doctor
set "HERE=%~dp0"
set "HERE=%HERE:~0,-1%"
set "HERE=%HERE:\=/%"
echo.
echo OpenCode sozlamasiga shuni qo'shing / Add this to the OpenCode settings, %USERPROFILE%\.config\opencode\opencode.jsonc:
echo   "plugins": ["%HERE%"]
pause
exit /b 0
:fail
pause
exit /b 1
