@echo off
rem Puts the project in YOUR private GitHub repository, waits for the builds, downloads them to dist\.
rem Uses the GitHub CLI you are already signed in to. Changes no global settings.
setlocal
cd /d "%~dp0.."
set "NAME=opencode-ovoz"
set "CRED=-c credential.helper= -c credential.helper="!gh auth git-credential""

where gh >nul 2>nul || (echo [XATO] GitHub CLI topilmadi: https://cli.github.com & goto :fail)
where git >nul 2>nul || (echo [XATO] Git topilmadi: https://git-scm.com & goto :fail)
if not exist .github\workflows\build.yml (echo [XATO] .github\workflows\build.yml yo'q. Zipni shu papka ustiga qayta oching. & goto :fail)
gh auth status --hostname github.com >nul 2>nul || (echo [XATO] GitHub'ga kirilmagan. Avval bajaring:  gh auth login & goto :fail)
set "LOGIN="
for /f "usebackq delims=" %%i in (`gh api user --jq .login`) do set "LOGIN=%%i"
if not defined LOGIN (echo [XATO] Akkaunt aniqlanmadi & goto :fail)
echo Akkaunt: %LOGIN%

set "SEEN="
for /f "usebackq delims=" %%i in (`gh repo view "%LOGIN%/%NAME%" --json visibility --jq .visibility 2^>nul`) do set "SEEN=%%i"
if not defined SEEN goto :create
if /i not "%SEEN%"=="PRIVATE" (echo [XATO] %LOGIN%/%NAME% repo bor va u yopiq emas. To'xtadim. & goto :fail)
echo Yopiq repo bor: %LOGIN%/%NAME%
goto :commit
:create
echo Yopiq repo ochilmoqda: %LOGIN%/%NAME%
gh repo create "%LOGIN%/%NAME%" --private --description "Offline voice typing for OpenCode" || goto :fail

:commit
if not exist .git\ (git init -q -b main || goto :fail)
git config user.name >nul || git config --local user.name "%LOGIN%"
git config user.email >nul || git config --local user.email "%LOGIN%@users.noreply.github.com"
git remote get-url origin >nul 2>nul || git remote add origin "https://github.com/%LOGIN%/%NAME%.git"
git add -A || goto :fail
git update-index --chmod=+x install.sh scripts/test_api.py scripts/gen_catalog.py
git diff --cached --quiet || git commit -q -m "ovoz core: offline speech to text for OpenCode"
git %CRED% push -u "https://github.com/%LOGIN%/%NAME%.git" HEAD:main
if errorlevel 1 (
  echo [XATO] Yuborilmadi. "workflow" haqida yozilgan bo'lsa, bajaring:  gh auth refresh -h github.com -s workflow
  goto :fail
)

for /f "delims=" %%i in ('git rev-parse HEAD') do set "SHA=%%i"
echo Yig'ish boshlanishini kutyapman...
set "RUN="
for /l %%n in (1,1,12) do if not defined RUN (
  timeout /t 5 /nobreak >nul
  for /f "usebackq delims=" %%i in (`gh run list -R "%LOGIN%/%NAME%" --commit %SHA% --limit 1 --json databaseId --jq ".[].databaseId"`) do set "RUN=%%i"
)
if not defined RUN (echo [XATO] Yig'ish boshlanmadi. Repo sahifasidagi Actions bo'limini tekshiring. & goto :fail)
gh run watch %RUN% -R "%LOGIN%/%NAME%" --exit-status --interval 15
set "BUILT=%errorlevel%"
if exist dist rmdir /s /q dist
mkdir dist
gh run download %RUN% -R "%LOGIN%/%NAME%" -D dist
if not "%BUILT%"=="0" (
  gh run view %RUN% -R "%LOGIN%/%NAME%" --log-failed > dist\errors.txt 2>&1
  echo [XATO] Ayrim yig'ishlar o'tmadi. Tafsilot: dist\errors.txt
  goto :fail
)
echo.
echo TAYYOR. Fayllar dist papkasida:
dir /b /s dist
pause
exit /b 0

:fail
echo.
pause
exit /b 1
