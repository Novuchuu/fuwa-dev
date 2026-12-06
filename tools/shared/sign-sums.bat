@echo off
rem Sign release\<version>\SHA256SUMS.txt into SHA256SUMS.txt.minisig, then check it.
rem fuwa-core reads those two names from the release folder and checks the minisign signature.
rem
rem   sign-sums.bat APPDIR RELEASEDIR          sign with signing\fuwa-release.key, then check
rem   sign-sums.bat APPDIR RELEASEDIR verify   check the signature that is already there
rem
rem The secret key is passwordless and lives only in signing\fuwa-release.key. minisign.exe is
rem signing\minisign.exe, or minisign on PATH. This script does not generate a key.
setlocal
set "HERE=%~1"
set "REL=%~2"
set "MODE=%~3"
if "%HERE%"=="" goto usage
if "%REL%"=="" goto usage
if "%HERE:~-1%"=="\" set "HERE=%HERE:~0,-1%"
if "%REL:~-1%"=="\" set "REL=%REL:~0,-1%"
if "%MODE%"=="" set "MODE=sign"
if /i not "%MODE%"=="sign" if /i not "%MODE%"=="verify" goto usage

set "SUMS=%REL%\SHA256SUMS.txt"
set "SIG=%REL%\SHA256SUMS.txt.minisig"
set "SECKEY=%HERE%\signing\fuwa-release.key"
set "PUB=%~dp0fuwa-release.pub"
set "MINISIGN=%HERE%\signing\minisign.exe"

if not exist "%SUMS%" (
  echo   SHA256SUMS.txt is missing, so it cannot be signed.
  exit /b 1
)
if not exist "%PUB%" (
  echo   The Fuwa release public key is missing: %PUB%
  exit /b 1
)
if not exist "%MINISIGN%" (
  where minisign >nul 2>nul
  if errorlevel 1 (
    echo   minisign was not found. Put minisign.exe in signing\ next to fuwa-release.key, or on PATH.
    echo   This script does not create a key.
    exit /b 1
  )
  set "MINISIGN=minisign"
)
if /i "%MODE%"=="verify" goto verify

if not exist "%SECKEY%" (
  echo   The release signing key is missing: signing\fuwa-release.key
  echo   Put the passwordless minisign secret key there. This script does not create a key.
  exit /b 1
)
"%MINISIGN%" -S -s "%SECKEY%" -m "%SUMS%" -x "%SIG%" -f
if errorlevel 1 (
  if exist "%SIG%" del /q "%SIG%"
  echo   minisign could not sign SHA256SUMS.txt.
  echo   The key must be the passwordless file signing\fuwa-release.key. No key was created.
  exit /b 1
)

:verify
if not exist "%SIG%" (
  echo   SHA256SUMS.txt.minisig is missing from the release folder.
  echo   Build the release again so the checksum file is signed. No key was created.
  exit /b 1
)
"%MINISIGN%" -V -p "%PUB%" -x "%SIG%" -m "%SUMS%"
if errorlevel 1 (
  echo   SHA256SUMS.txt.minisig does not match the Fuwa release public key.
  echo   The release was not accepted. No key was created.
  exit /b 1
)
if /i "%MODE%"=="verify" (
  echo   Checked SHA256SUMS.txt.minisig.
) else (
  echo   Signed SHA256SUMS.txt and checked SHA256SUMS.txt.minisig.
)
exit /b 0

:usage
echo usage: sign-sums.bat APPDIR RELEASEDIR [sign or verify]
exit /b 2
