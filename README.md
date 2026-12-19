<div align="center">

# 🛡️ Windows Sandbox Manager

**Your sandbox. Your settings. Your Windows.**

A lightweight Windows launcher for the built-in Windows Sandbox and independent Hyper-V virtual machines.

![Windows x64](https://img.shields.io/badge/Windows-x64-0078D4?style=flat-square&logo=windows&logoColor=white)
![Rust 3.1.6](https://img.shields.io/badge/Rust-3.1.6-orange?style=flat-square&logo=rust&logoColor=white)
![C%23 2.18](https://img.shields.io/badge/C%23-2.18-512BD4?style=flat-square&logo=dotnet&logoColor=white)
![Build](https://github.com/massedsandbox/WindowsSandboxManager/actions/workflows/build.yml/badge.svg)

[![Download Rust](https://img.shields.io/badge/Download-Rust%203.1.6%20%7C%201.33%20MiB-CE422B?style=for-the-badge&logo=rust&logoColor=white)](https://github.com/massedsandbox/WindowsSandboxManager/releases/download/v3.1.6/WindowsSandboxManager_Rust_v3.1.6.exe)
[![Download CSharp](https://img.shields.io/badge/Download-C%23%202.18%20%7C%20448%20KiB-512BD4?style=for-the-badge&logo=dotnet&logoColor=white)](https://github.com/massedsandbox/WindowsSandboxManager/releases/download/v3.1/WindowsSandboxManager_CSharp_v2.18.exe)

[Features](#features) • [Quick start](#quick-start) • [Malware-lab](#malware-lab) • [Build from source](#build-from-source) • [Русский](#русский)

[Rust 3.1.6 release notes](https://github.com/massedsandbox/WindowsSandboxManager/releases/tag/v3.1.6) · [C# 2.18 release notes](https://github.com/massedsandbox/WindowsSandboxManager/releases/tag/v3.1)

</div>

---

## Choose your edition

| | 🦀 Rust 3.1.6 | 💜 C# 2.18 |
|:---|:---|:---|
| Executable | 1.33 MiB | 448 KiB |
| Interface | Native Win32 | .NET WinForms |
| Independent executable | ✅ | ✅ |
| PowerShell dependency | None | None |
| Additional Rust compiler or SDK to run | Not required | Not required |
| Status | Recommended preview | Alternative edition |

Rust 3.1.6 initialized its main window in **123 ms** in a Windows GitHub Actions smoke test. This is a single CI measurement, not a guarantee for every PC. It lazily creates tabs and runs longer operations outside the UI thread. Both editions are built in GitHub Actions.

## Features

### 🖥️ Four Windows profiles

- **Original Windows Sandbox** — launches Microsoft's built-in sandbox using the host Windows version.
- **Windows 10 Enterprise LTSC 2019** — build 17763, independent Hyper-V VM.
- **Windows 11** — supported newer x64 image builds.
- **Windows 11 21H2** — build 22000, an older profile for compatibility and experimentation.

The Hyper-V profiles require compatible, legitimately obtained Windows media. The original Sandbox cannot switch to a different host OS version.

### ⚙️ Configure before launching

- Host RAM and logical CPU detection. Rust allows positive RAM values up to physical host memory, warns about low allocations or limited free RAM, and leaves guest-specific limits to Windows.
- Guest memory, virtual CPUs, disk capacity and monitored host disk budget.
- Dynamic / fixed-size VHDX options and checkpoint-based session reset.
- Network toggle and virtual switch selection for Hyper-V.
- Camera, microphone and clipboard / file redirection controls. Availability depends on the selected mode and Windows guest settings.
- Custom wallpaper and C: volume label for the original Sandbox.
- Emergency power-off for managed Hyper-V VMs.

### 💿 Windows image tools

- Import an existing VHDX or deploy from ISO, WIM or ESD with DISM.
- Select a matching image edition before deploying.
- Normalize WMI storage drive letters and verify the underlying device and partition before deployment; refuse mismatched or system disks.
- Check Hyper-V and existing profile folders before large image downloads; request explicit administrator elevation only for Hyper-V operations. VMMS availability is diagnosed read-only. Failed preparation data is preserved, never overwritten.
- Download supported official Windows images, with transfer speed and progress.
- Download custom HTTPS images with publisher-provided SHA-256 verification.
- Compact eligible offline dynamic VHDX files and optionally clean up Windows components.
- Keep a separate write layer where supported, rather than copying the full image every session.
- **Dynamic Base Lab:** experimental file deduplication, host-file hash matching and block compression with a 3 GiB output limit. This is a research file store, **not a bootable alternate Windows image**.

### 🎨 Appearance and settings

- Dark interface, holiday theme and optional snowfall.
- Hover effects, animated navigation and configurable appearance quality.
- Liquid Glass-inspired styling with supported Windows DWM effects (not physical glass refraction).
- Russian, Ukrainian and English language choices; some diagnostics remain English.
- Full-screen mode (F11), and optional window / profile preferences.

## Malware LAB

A defensive monitoring and isolation workspace for Windows guests.

| Function | Description |
|:---|:---|
| VM status | Detect older and newer Sandbox clients independently from Hyper-V every 10 seconds. Client presence does not prove the guest is ready. |
| Guest app staging | Optionally map one selected EXE read-only into a fresh native audit LAB; launch it manually in the guest, subject to existing Windows protection. |
| Guest observation | Default Sandbox LAB opens the unchanged, SHA-256-pinned C# 2.18 guest observer through a dedicated read-only mapping. Click Start watching in the guest. The host launcher is native Rust and never executes the embedded C# observer on the host. Optional direct Rust observer and native Windows auditing (64 MiB rolling Security log) remain available; Windows application-control policy is unchanged and may block either EXE. |
| Open guest logs | Open Event Viewer or Resource Monitor in an existing Sandbox session through the installed Windows Sandbox CLI, when supported; no folder mapping or changes to isolation. |
| Protected Hyper-V | Requires an eligible managed VM, disables network and device redirection, and separates session writes. |
| Emergency shutdown | Request immediate power-off of the selected managed VM. |
| Automatic guest shutdown | Optional configurable file / ACL activity thresholds while the observer is running. |

> [!WARNING]
> This is a preview and **not a guaranteed malware containment boundary**. The observer is best-effort, can miss events or be interfered with, and is not an antivirus. Never run suspicious files on the host. Review Hyper-V settings and use isolated, disposable test systems. Guest disks are writable during normal operation; a reset does not prevent every possible attack or escape.

## Quick start

1. Download one **EXE** using the buttons above; no separate backend folder is needed.
2. Make sure your Windows edition supports the required Windows Sandbox or Hyper-V feature, with hardware virtualization enabled.
3. Choose a profile, configure resources and launch. The original Sandbox uses the host's Windows version.
4. For a separate Windows profile, prepare an image or import a compatible powered-off VHDX. Finish Windows first-run setup once, shut down the VM, then mark setup complete.
5. Run Hyper-V management operations as administrator when required. Windows 11 may require virtual TPM configuration in Hyper-V Manager.

Image download availability and licensing vary. Windows Sandbox Manager does not ship Windows ISO files, activation keys or licenses.

> [!NOTE]
> The host disk budget is monitored while the launcher stays open; it is not a hard storage quota. Temporary downloads and installation can need additional space. Actual installed Windows disk use depends on the image. The executable is unsigned and may trigger Windows reputation warnings. Check its SHA-256 against the release before execution.

## Build from source

The host implementations live independently in this repository. Rust 3.1.6 embeds the exact released C# 2.18 EXE for optional guest-only monitoring compatibility; it is not a separately installed backend. See [embedded observer provenance](Rust/embedded/README.md).

| Path | Purpose |
|---|---|
| [Rust/](Rust/) | Native Rust Win32 implementation |
| [CSharp/](CSharp/) | C# implementation |
| [ci/](ci/) | Build scripts and runtime notes |
| [Actions](https://github.com/massedsandbox/WindowsSandboxManager/actions) | Windows CI and published build artifacts |

On a Windows development machine:

```bat
:: Rust (Rust MSVC toolchain)
ci\build-rust.cmd

:: C# (.NET Framework compiler)
ci\build-csharp.cmd
```

The Rust build uses native Windows APIs, WMI COM, Virtdisk, WinHTTP and DISM. The CI verifies the executable format, configuration, image parsing, compression/hashing, WMI and lazy tab creation. Native directory-change, TSV and Windows audit XML parsing tests pass. Embedded-observer SHA-256 and staging tests, drive-letter normalization and device-identity comparison tests, VMMS diagnostic mapping tests, native directory-change and audit parsing tests pass. Full real-host VHDX creation and Hyper-V access still need validation. Actual Sandbox guest observer launch, native audit setup and Hyper-V runtime tests are still pending. See [Rust runtime notes](ci/RUN_RUST.txt).

## Русский

**Windows Sandbox Manager** — лёгкий лаунчер оригинального Windows Sandbox и отдельных виртуальных машин Windows 10 LTSC 2019 / Windows 11 / Windows 11 21H2.

- Выбор системы, ОЗУ, процессоров, размера виртуального диска и сетевых настроек.
- Подготовка Windows из ISO/WIM/ESD, импорт VHDX, загрузка образов и сжатие дисков.
- Malware LAB с журналами событий, аварийным отключением и настраиваемыми порогами.
- Анимации, темы, снег, Liquid Glass, переключение языков и полноэкранный режим.

**[Скачать Rust 3.1.6](https://github.com/massedsandbox/WindowsSandboxManager/releases/download/v3.1.6/WindowsSandboxManager_Rust_v3.1.6.exe)** · **[Скачать C# 2.18](https://github.com/massedsandbox/WindowsSandboxManager/releases/download/v3.1/WindowsSandboxManager_CSharp_v2.18.exe)**

Rust — быстрый самостоятельный лаунчер, C# — альтернативная версия. В Rust встроен неизменённый наблюдатель C# 2.18 для запуска только внутри Sandbox; Smart App Control не отключается. Для наблюдения нажмите «Начать наблюдение» в госте. Логи остаются в госте, общей папки для записи нет. Релиз предварительный; полное тестирование Hyper-V ещё впереди. Malware LAB не гарантирует абсолютную изоляцию. Dynamic Base Lab не заменяет загрузочный VHDX.

---

<div align="center">

Made by [massed](https://github.com/massedsandbox) · [Report a bug or suggest a feature](https://github.com/massedsandbox/WindowsSandboxManager/issues)

Independent project — not affiliated with Microsoft.

</div>
