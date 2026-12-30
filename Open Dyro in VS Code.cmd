@echo off
setlocal
cd /d "%~dp0"
if not exist "target\code-extensions\dyro.dyro-vscode-0.8.1" (
  call code --user-data-dir "%CD%\target\code-profile" --extensions-dir "%CD%\target\code-extensions" --install-extension "%CD%\release\dyro-0.8.1-win32-x64.vsix" || exit /b 1
)
call code --user-data-dir "%CD%\target\code-profile" --extensions-dir "%CD%\target\code-extensions" "%CD%" "%CD%\examples\sum_even.dyh"
