@echo off
rem Plain console installer build. The app's tools\install-plain.bat passes the app folder.
rem Your data is kept: it lives in your user profile, not in the program folder.
setlocal
set "HERE=%~1"
if "%HERE%"=="" (
  echo usage: install-plain.bat APPDIR
  exit /b 2
)
if "%HERE:~-1%"=="\" set "HERE=%HERE:~0,-1%"
for /f "usebackq delims=" %%L in (`powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0read-manifest.ps1" -AppRoot "%HERE%"`) do set "MANIFEST=%%L"
for /f "tokens=1,2,3 delims=|" %%a in ("%MANIFEST%") do (
  set "SLUG=%%a"
  set "NAME=%%b"
  set "REPO=%%c"
)
if not defined SLUG (
  echo   Could not read fuwa-app.json next to this script's app folder.
  exit /b 1
)
set "APP=%HERE%\app"
set "OUT=%APP%\src-tauri\target\release\bundle\nsis"
title %NAME% installer
echo.
echo   Building the %NAME% installer. This takes several minutes the first time.
echo   Leave this window open. The installer opens by itself when it is ready.
echo.
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where npm >nul 2>nul
if errorlevel 1 goto nonode
where cargo >nul 2>nul
if errorlevel 1 goto norust
if not exist "%HERE%\..\fuwa-core\src" (
  where gh >nul 2>nul && gh repo clone Novuchuu/fuwa-core "%HERE%\..\fuwa-core"
)
if not exist "%HERE%\..\fuwa-core\src" goto nocore
taskkill /im %SLUG%.exe /f >nul 2>nul
cd /d "%APP%"
if exist "node_modules\.bin\tauri.cmd" goto havemods
call npm ci
if errorlevel 1 goto fail
:havemods
if exist "%OUT%\*-setup.exe" del /q "%OUT%\*-setup.exe"
call npm run tauri build -- --bundles nsis
if errorlevel 1 goto fail
set "SETUP="
for %%f in ("%OUT%\*-setup.exe") do set "SETUP=%%f"
if not defined SETUP goto fail
copy /y "%SETUP%" "%HERE%\%NAME% Setup.exe" >nul
echo.
echo   Done. Opening the installer. A copy is saved next to this file as "%NAME% Setup.exe".
start "" "%SETUP%"
exit /b 0

:nocore
echo   ..\fuwa-core is missing. Put the fuwa-core folder next to this app and run this file again.
pause
exit /b 1

:nonode
echo   Node.js was not found. Install it from https://nodejs.org and run this file again.
pause
exit /b 1

:norust
echo   Rust was not found. Install it from https://rustup.rs and run this file again.
pause
exit /b 1

:fail
echo.
echo   The installer could not be built. The reason is in the text above; copy it if you want help with it.
echo.
pause
exit /b 1
