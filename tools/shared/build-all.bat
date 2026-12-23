@echo off
rem Builds the Windows installer and the signed Android APK into release\<version>\.
rem Then signs SHA256SUMS.txt into SHA256SUMS.txt.minisig (sign-sums.bat). Never creates a key.
rem The app's build-all.bat passes the app folder. "verify" runs that app's npm run verify
rem after checking that ..\fuwa-core is next to the app. "nopause" does not wait at the end.
setlocal
set "HERE=%~1"
set "MODE=%~2"
if "%HERE%"=="" goto usage
if "%HERE:~-1%"=="\" set "HERE=%HERE:~0,-1%"
if /i not "%MODE%"=="verify" goto noverify
python3 "%~dp0layout.py" verify "%HERE%"
exit /b %errorlevel%
:noverify
if "%MODE%"=="" (
  start "" conhost.exe --headless powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "%HERE%\tools\builder.ps1"
  exit /b 0
)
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
set "NSIS=%APP%\src-tauri\target\release\bundle\nsis"
title %NAME%: build everything
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where npm >nul 2>nul
if errorlevel 1 (
  echo   Node.js was not found. Install it from nodejs.org, then try again.
  goto fail
)
where cargo >nul 2>nul
if errorlevel 1 (
  echo   Rust was not found. Install it from rustup.rs, then try again.
  goto fail
)
if not exist "%HERE%\..\fuwa-core\src" (
  where gh >nul 2>nul && gh repo clone Novuchuu/fuwa-core "%HERE%\..\fuwa-core"
)
if not exist "%HERE%\..\fuwa-core\src" (
  echo   ..\fuwa-core is missing. Put the fuwa-core folder next to this app.
  goto fail
)
python3 "%~dp0layout.py" core "%HERE%"
if errorlevel 1 goto fail
cd /d "%APP%"
set "VER="
for /f "delims=" %%v in ('node -p "require('./package.json').version"') do set "VER=%%v"
if not defined VER goto fail
set "REL=%HERE%\release\%VER%"
echo.
echo   Building %NAME% %VER%: the Windows installer, then the Android APK.
echo   Using ..\fuwa-core
echo   This takes a while (longest the first time). Leave this window open.
echo.
echo   [1/3] Packages
call npm install --no-audit --no-fund
if errorlevel 1 goto fail
echo.
echo   [2/3] Windows installer
if exist "%NSIS%\*-setup.exe" del /q "%NSIS%\*-setup.exe"
call npm run tauri build -- --bundles nsis
if errorlevel 1 goto fail
set "SETUP="
for %%f in ("%NSIS%\*-setup.exe") do set "SETUP=%%f"
if not defined SETUP goto fail
echo.
echo   [3/3] Android APK (details in apk\build-log.txt)
call "%HERE%\build-apk.bat"
if errorlevel 1 (
  echo   The APK build failed. The end of apk\build-log.txt says why.
  goto fail
)
if not exist "%REL%" mkdir "%REL%"
copy /y "%SETUP%" "%REL%\%SLUG%-%VER%-setup.exe" >nul
copy /y "%HERE%\apk\%SLUG%-latest.apk" "%REL%\%SLUG%-%VER%.apk" >nul
powershell -NoProfile -Command "Get-FileHash -Algorithm SHA256 -LiteralPath '%REL%\%SLUG%-%VER%-setup.exe','%REL%\%SLUG%-%VER%.apk' | ForEach-Object { $_.Hash.ToLower() + '  ' + (Split-Path $_.Path -Leaf) } | Set-Content -Encoding ascii -LiteralPath '%REL%\SHA256SUMS.txt'"
if errorlevel 1 (
  echo   Could not write SHA256SUMS.txt.
  goto signfail
)
call "%~dp0sign-sums.bat" "%HERE%" "%REL%"
if errorlevel 1 goto signfail
echo.
echo   Done. In release\%VER%:
echo     %SLUG%-%VER%-setup.exe
echo     %SLUG%-%VER%.apk
echo     SHA256SUMS.txt
echo     SHA256SUMS.txt.minisig
set "TESTKEY="
if exist "%HERE%\apk\test-key-signing" set "TESTKEY=1"
findstr /c:"No release key found" "%HERE%\apk\build-log.txt" >nul 2>nul
if not errorlevel 1 set "TESTKEY=1"
if defined TESTKEY (
  echo.
  echo   Note: the APK is signed with the TEST key, because signing\ is missing. Don't publish it.
  if /i not "%MODE%"=="nopause" pause
  exit /b 3
)
echo.
if /i not "%MODE%"=="nopause" pause
exit /b 0

:signfail
echo.
echo   Stopped: SHA256SUMS.txt was not signed. This is not a release.
echo.
if /i not "%MODE%"=="nopause" pause
exit /b 1

:fail
echo.
echo   Something went wrong; see above. Nothing in release\%VER% was changed.
echo.
if /i not "%MODE%"=="nopause" pause
exit /b 1

:usage
echo usage: build-all.bat APPDIR [console^|nopause^|verify]
exit /b 2
