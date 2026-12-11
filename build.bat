@echo off
rem Build Flash Title Cards and its setup: dist\FlashTitleCards-Setup-<version>.exe
rem Run from this folder. Installs Rust and the C++ build tools the first time if needed.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build.ps1"
if errorlevel 1 (
  echo.
  echo Build failed - copy the errors above and send them over.
  pause
  exit /b 1
)
pause
