@echo off
call "%~dp0build-csharp.cmd"
if errorlevel 1 exit /b 1
call "%~dp0build-rust.cmd"
exit /b %errorlevel%
