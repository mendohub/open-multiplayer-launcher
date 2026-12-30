@echo off
setlocal

cd /d "%~dp0"

echo ============================================
echo  Open Multiplayer Launcher - portable launcher
echo  Target: i686-pc-windows-msvc
echo ============================================
echo.

where rustup >nul 2>nul
if errorlevel 1 (
  echo [ERROR] Rust ^(rustup^) was not found in PATH.
  if not defined CI pause
  exit /b 1
)

rem rustup installs by itself the toolchain and target of native\rust-toolchain.toml.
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

rem The settings are saved next to the executable, so this folder is kept.
if not exist "portable" mkdir "portable"
copy /y "native\target\i686-pc-windows-msvc\release\omp-launcher.exe" "portable\omp-launcher.exe" >nul
if errorlevel 1 (
  echo.
  echo [ERROR] portable\omp-launcher.exe could not be replaced. Close the launcher and try again.
  if not defined CI pause
  exit /b 1
)

rem The launcher had these names before. Links and settings move to the new one by themselves.
for %%n in (samp-launcher samp-evolved) do if exist "portable\%%n.exe" del "portable\%%n.exe" >nul 2>nul
if exist "portable\samp-evolved.exe" (
  echo.
  echo [ERROR] portable\samp-evolved.exe, the previous name, is open. Close the launcher and try again.
  if not defined CI pause
  exit /b 1
)

rem Windows keeps showing the icon of the previous executable until it is told to look again.
powershell -NoProfile -Command "Add-Type -Namespace W -Name Shell -MemberDefinition '[DllImport(\"shell32.dll\")] public static extern void SHChangeNotify(int e, uint f, IntPtr a, IntPtr b);'; [W.Shell]::SHChangeNotify(0x08000000, 0x1000, [IntPtr]::Zero, [IntPtr]::Zero)" >nul 2>nul

echo.
echo [OK] Build completed successfully: portable\omp-launcher.exe
if not defined CI pause
exit /b 0
