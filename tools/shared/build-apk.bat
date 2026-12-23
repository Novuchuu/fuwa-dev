@echo off
rem Builds the Android APK. The app's build-apk.bat passes the app folder, a signing mode, and the key alias.
rem   make  create signing\<slug>-release.keystore when it is missing, then sign with it
rem   test  sign with that keystore when it is there, otherwise the test key
setlocal
set "HERE=%~1"
set "MODE=%~2"
set "ALIAS=%~3"
if "%HERE%"=="" goto usage
if "%HERE:~-1%"=="\" set "HERE=%HERE:~0,-1%"
if "%ALIAS%"=="" set "ALIAS=fuwa"
if /i not "%MODE%"=="make" if /i not "%MODE%"=="test" goto usage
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
set "OUT=%HERE%\apk"
set "SIGN=%HERE%\signing"
set "LOG=%OUT%\build-log.txt"
if not exist "%OUT%" mkdir "%OUT%"
echo RUNNING> "%OUT%\build-status.txt"
cd /d "%HERE%\app"
if not defined JAVA_HOME set "JAVA_HOME=C:\Program Files\Android\Android Studio\jbr"
if not defined ANDROID_HOME set "ANDROID_HOME=%LOCALAPPDATA%\Android\Sdk"
if not defined NDK_HOME for /d %%d in ("%ANDROID_HOME%\ndk\*") do set "NDK_HOME=%%d"
echo JAVA_HOME=%JAVA_HOME% > "%LOG%"
echo ANDROID_HOME=%ANDROID_HOME% >> "%LOG%"
echo NDK_HOME=%NDK_HOME% >> "%LOG%"
echo Installing packages...
call npm install --no-audit --no-fund >> "%LOG%" 2>&1
if errorlevel 1 goto fail
set "ABI=--target aarch64"
if defined FUWA_ALL_ABIS set "ABI="
echo Building (several minutes the first time)...
call npm run tauri android build -- --apk %ABI% >> "%LOG%" 2>&1
if errorlevel 1 goto fail
set "APK=%HERE%\app\src-tauri\gen\android\app\build\outputs\apk\universal\release\app-universal-release-unsigned.apk"
if not exist "%APK%" goto fail
for /d %%d in ("%ANDROID_HOME%\build-tools\*") do set "BT=%%d"
if not defined BT (
  echo   Android build-tools were not found under ANDROID_HOME. >> "%LOG%"
  echo   Android build-tools were not found under ANDROID_HOME.
  goto fail
)
set "KS=%SIGN%\%SLUG%-release.keystore"
set "PW=%SIGN%\keystore-password.txt"
if /i "%MODE%"=="make" (
  if not exist "%KS%" (
    echo Making %NAME%'s signing key in the signing folder. Back that folder up!
    if not exist "%SIGN%" mkdir "%SIGN%"
    powershell -NoProfile -Command "$b = New-Object byte[] 24; [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($b); [IO.File]::WriteAllText('%PW%', [Convert]::ToBase64String($b).Replace('/','x').Replace('+','y'))" >> "%LOG%" 2>&1
    call "%JAVA_HOME%\bin\keytool.exe" -genkeypair -keystore "%KS%" -alias %ALIAS% -keyalg RSA -keysize 4096 -validity 36500 -storepass:file "%PW%" -keypass:file "%PW%" -dname "CN=%NAME%" >> "%LOG%" 2>&1
    if errorlevel 1 goto fail
  )
  call "%BT%\apksigner.bat" sign --ks "%KS%" --ks-key-alias %ALIAS% --ks-pass "file:%PW%" --out "%OUT%\%SLUG%-latest.apk" "%APK%" >> "%LOG%" 2>&1
  if not errorlevel 1 if exist "%OUT%\test-key-signing" del /q "%OUT%\test-key-signing"
) else (
  if exist "%KS%" (
    call "%BT%\apksigner.bat" sign --ks "%KS%" --ks-key-alias %ALIAS% --ks-pass "file:%PW%" --out "%OUT%\%SLUG%-latest.apk" "%APK%" >> "%LOG%" 2>&1
    if not errorlevel 1 if exist "%OUT%\test-key-signing" del /q "%OUT%\test-key-signing"
  ) else (
    echo No release key found, signing with the test key. >> "%LOG%"
    echo test> "%OUT%\test-key-signing"
    call "%BT%\apksigner.bat" sign --ks "%OUT%\debug.keystore" --ks-pass pass:android --out "%OUT%\%SLUG%-latest.apk" "%APK%" >> "%LOG%" 2>&1
  )
)
if errorlevel 1 goto fail
for /f "delims=" %%v in ('node -p "require('./package.json').version"') do echo %%v> "%OUT%\%SLUG%-latest.version"
echo DONE> "%OUT%\build-status.txt"
echo Done: apk\%SLUG%-latest.apk
exit /b 0
:fail
echo FAILED> "%OUT%\build-status.txt"
echo Something went wrong. The details are in apk\build-log.txt
exit /b 1
:usage
echo usage: build-apk.bat APPDIR make^|test [alias]
exit /b 2
