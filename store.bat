@echo off
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File src-tauri\store\store.ps1 %*
pause
