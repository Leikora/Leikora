@echo off
cd /d "%~dp0"
cargo build --release -p leikora || (pause & exit /b 1)
if not exist dist mkdir dist
copy /y target\release\leikora.exe dist\Leikora.exe >nul
echo Fertig: dist\Leikora.exe
pause
