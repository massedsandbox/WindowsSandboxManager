@echo off
setlocal
cd /d "%~dp0.."
if not exist "out\CSharp" mkdir "out\CSharp"
if not exist "out\Rust\backend" mkdir "out\Rust\backend"
set "CSC=%SystemRoot%\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if not exist "%CSC%" (
  echo .NET Framework C# compiler not found.
  exit /b 1
)
pushd CSharp
"%CSC%" /nologo /target:winexe /platform:x64 /optimize+ /codepage:65001 /utf8output /out:"..\out\CSharp\WindowsSandboxManager.exe" /win32manifest:"src\app.manifest" /win32icon:"src\app.ico" /reference:System.dll /reference:System.Core.dll /reference:System.Drawing.dll /reference:System.Windows.Forms.dll /reference:System.Management.dll /reference:System.Xml.dll /reference:System.Xml.Linq.dll "src\AssemblyInfo.cs" "src\Localization.cs" "src\OfficialDownload.cs" "src\Wmi.cs" "src\HyperV.cs" "src\Deployment.cs" "src\DynamicBase.cs" "src\ImageDownload.cs" "src\NativeAppearance.cs" "src\DownloadMeter.cs" "src\ModernTheme.cs" "src\GlassBackdrop.cs" "src\DiskBudget.cs" "src\LauncherSettings.cs" "src\MalwareLab.cs" "src\Program.cs"
if errorlevel 1 exit /b 1
popd
exit /b 0
