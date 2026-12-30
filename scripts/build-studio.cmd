@echo off
setlocal
cd /d "%~dp0.."
if not exist release mkdir release
cargo build --release --target-dir target/stress || exit /b 1
copy /y target\stress\release\dyro.exe release\dyro.exe >nul || exit /b 1
"%SystemRoot%\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /platform:x64 /optimize+ /out:"release\Dyro Studio.exe" /resource:release\dyro.exe,dyro.exe /reference:System.Windows.Forms.dll,System.Drawing.dll,System.Web.Extensions.dll,Microsoft.CSharp.dll studio\windows\Studio.cs || exit /b 1
start "" /wait "release\Dyro Studio.exe" --self-test
exit /b %errorlevel%
