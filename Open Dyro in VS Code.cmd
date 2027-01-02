@echo off
setlocal
cd /d "%~dp0"
for /f "delims=" %%V in ('powershell.exe -NoProfile -Command "(Get-Content -Raw editors/vscode/package.json | ConvertFrom-Json).version"') do set "DYRO_EXT=%%V"
if not defined DYRO_EXT exit /b 1
if not exist "target\code-extensions\dyro.dyro-vscode-%DYRO_EXT%\package.json" if not exist "target\code-extensions\dyro.dyro-vscode-%DYRO_EXT%-win32-x64\package.json" (
  call code --user-data-dir "%CD%\target\code-profile" --extensions-dir "%CD%\target\code-extensions" --force --install-extension "%CD%\release\dyro-%DYRO_EXT%-win32-x64.vsix" || exit /b 1
)
call code --user-data-dir "%CD%\target\code-profile" --extensions-dir "%CD%\target\code-extensions" "%CD%" "%CD%\examples\sum_even.dyh"
