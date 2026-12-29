@echo off
cd /d "%~dp0"
cargo tauri --version >nul 2>&1 || cargo install tauri-cli --version ^^2 --locked || (pause & exit /b 1)
cargo tauri build || (pause & exit /b 1)
if not exist dist mkdir dist
copy /y target\release\bundle\nsis\Leikora_*-setup.exe dist\ >nul
echo Fertig: der Installer liegt im Ordner dist
pause
