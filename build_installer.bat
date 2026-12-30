@echo off
setlocal

cd /d "%~dp0"

echo ============================================
echo  Open Multiplayer Launcher - installer
echo  Result: dist\omp-launcher-VERSION.msi
echo ============================================
echo.

where rustup >nul 2>nul
if errorlevel 1 (
  echo [ERROR] Rust ^(rustup^) was not found in PATH.
  if not defined CI pause
  exit /b 1
)

rem The same build as build.bat, without touching the portable folder.
rem The folder of the user, which Rust writes in the messages of errors, is left out.
pushd native
cargo build --release --locked --target i686-pc-windows-msvc --config "target.i686-pc-windows-msvc.rustflags=['--remap-path-prefix','%USERPROFILE%=~']"
set "BUILD_RESULT=%errorlevel%"
popd
if not "%BUILD_RESULT%"=="0" (
  echo.
  echo [ERROR] Build failed. Review the output above.
  if not defined CI pause
  exit /b 1
)

echo.
powershell -NoProfile -ExecutionPolicy Bypass -File "installer\build.ps1" -Launcher "native\target\i686-pc-windows-msvc\release\omp-launcher.exe"
if errorlevel 1 (
  echo.
  echo [ERROR] The installer could not be made. Review the output above.
  if not defined CI pause
  exit /b 1
)

echo.
echo [OK] The installer is in the dist folder.
if not defined CI pause
exit /b 0
