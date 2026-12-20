<div align="center">

# 🛡️ Windows Sandbox Manager

**Your sandbox. Your settings. Your Windows.**

A lightweight Windows launcher for the built-in Windows Sandbox and independent Hyper-V virtual machines.

![Windows x64](https://img.shields.io/badge/Windows-x64-0078D4?style=flat-square&logo=windows&logoColor=white)
![Rust 3.3.0-rc.9](https://img.shields.io/badge/Rust-3.3.0--rc.9-orange?style=flat-square&logo=rust&logoColor=white)
![C%23 2.18](https://img.shields.io/badge/C%23-2.18-512BD4?style=flat-square&logo=dotnet&logoColor=white)
![Build](https://github.com/massedsandbox/WindowsSandboxManager/actions/workflows/build.yml/badge.svg)

[![Download Rust](https://img.shields.io/badge/Download-Rust%203.3.0--rc.9%20%7C%201.43%20MiB-CE422B?style=for-the-badge&logo=rust&logoColor=white)](https://github.com/massedsandbox/WindowsSandboxManager/releases/download/v3.3.0-rc.9/WindowsSandboxManager_Rust_v3.3.0-rc.9.exe)
[![Download CSharp](https://img.shields.io/badge/Download-C%23%202.18%20%7C%20448%20KiB-512BD4?style=for-the-badge&logo=dotnet&logoColor=white)](https://github.com/massedsandbox/WindowsSandboxManager/releases/download/v3.1/WindowsSandboxManager_CSharp_v2.18.exe)

[Features](#features) • [Quick start](#quick-start) • [Malware-lab](#malware-lab) • [Build from source](#build-from-source) • [Русский](#русский)

[Rust 3.3.0-rc.9 release notes](https://github.com/massedsandbox/WindowsSandboxManager/releases/tag/v3.3.0-rc.9) · [C# 2.18 release notes](https://github.com/massedsandbox/WindowsSandboxManager/releases/tag/v3.1)

</div>

---

## Choose your edition

| | 🦀 Rust 3.3.0-rc.9 | 💜 C# 2.18 |
|:---|:---|:---|
| Executable | 1.43 MiB | 448 KiB |
| Interface | Native Win32 | .NET WinForms |
| Independent executable | ✅ | ✅ |
| PowerShell dependency | None | None |
| Additional Rust compiler or SDK to run | Not required | Not required |
| Status | Release candidate | Alternative edition |

Rust 3.3.0-rc.9 initialized its main window in **72 ms** in a Windows GitHub Actions smoke test. This is a single CI measurement, not a guarantee for every PC. It lazily creates tabs and runs longer operations outside the UI thread. Both editions are built in GitHub Actions.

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
- Original Sandbox camera, microphone and clipboard / file redirection controls. Rust Hyper-V uses Basic Session without these redirections; C# retains its original behavior.
- Custom wallpaper and C: volume label for the original Sandbox.
- Emergency power-off for managed Hyper-V VMs, a permanent preparation cancellation indicator, and explicit Stop VM setup after boot. The target profile is pinned during operations.

### 💿 Windows image tools

- Rust: import an existing VHDX or install Windows **inside Hyper-V** from a bootable Windows x64 ISO. Create the blank guest VHDX and attach two read-only virtual DVDs (Windows installer and generated answer file). The Rust launcher does not mount VHDX or ISO on the host.
- Guest Setup partitions only the new owned blank VHDX, with disk wiping disabled, and requests Compact OS. The known pinned official historical ISOs select the first image; other media can require edition selection. Check the installed build and edition in the guest.
- C# 2.18 retains the prior DISM deployment path. Rust WIM/ESD are separately downloadable; a bootable ISO is required for guest Setup. Dynamic Base Lab accepts standalone WIM (no ISO mounting).
- Check Hyper-V and existing profile folders before large image downloads; request explicit administrator elevation only for Hyper-V operations. VMMS availability is diagnosed read-only. Failed preparation data is preserved, never overwritten.
- Download supported official Windows images, with transfer speed and progress.
- Download custom HTTPS images with publisher-provided SHA-256 verification.
- **Ready-made VHDX:** select a Windows profile, click Get ready-made VHDX, enter a trusted direct HTTPS URL and publisher SHA-256, then Download & prepare VM (explicit administrator elevation). No bundled ready-made images or verified official URLs. Validates file signature, size, SHA-256, standalone Hyper-V metadata, and disk reserve. The verified new disk is moved into the profile without a second full copy; VM stays off. On first boot, networking and selected integration are disabled until setup is marked ready. Verify the Windows edition, build, architecture and license in the guest. Requires Gen 2 UEFI x64 bootable VHDX; Windows 11 may require enabling vTPM in Hyper-V Manager. No host disk mounting.
- Compact eligible offline dynamic VHDX files in Pretrimmed mode without mounting; run component cleanup inside a trusted guest in the Rust edition.
- Keep a separate write layer where supported, rather than copying the full image every session.
- **Dynamic Base Lab:** experimental file deduplication, host-file hash matching and block compression with a 3 GiB output limit. This is a research file store, **not a bootable alternate Windows image**.

### 🎨 Appearance and settings

- Dark interface, holiday theme and optional snowfall.
- Hover effects with independent per-button fading (RC3 fixes stuck highlights during rapid mouse movement), animated navigation (RC4 limits redraws to the sidebar indicator and clips child controls), and configurable appearance quality.
- Liquid Glass-inspired styling with supported Windows DWM effects (not physical glass refraction).
- Russian, Ukrainian and English language choices; some diagnostics remain English.
- Full-screen mode (F11), and optional window / profile preferences.
- Read-only Hyper-V readiness report, selected VM folder shortcut, and copy last operation/error from Settings.

## Malware LAB

A defensive monitoring and isolation workspace for Windows guests.

| Function | Description |
|:---|:---|
| VM status | Detect older and newer Sandbox clients independently from Hyper-V every 10 seconds. Client presence does not prove the guest is ready. |
| Guest app staging | Optionally map one selected EXE read-only into a fresh native audit LAB; launch it manually in the guest, subject to existing Windows protection. |
| Guest observation | Default Sandbox LAB opens the unchanged, SHA-256-pinned C# 2.18 guest observer through a dedicated read-only mapping. Click Start watching in the guest. The host launcher is native Rust and never executes the embedded C# observer on the host. Optional direct Rust observer and native Windows auditing (64 MiB rolling Security log) remain available; Windows application-control policy is unchanged and may block either EXE. |
| Open guest logs | Open Event Viewer or Resource Monitor in an existing Sandbox session through the installed Windows Sandbox CLI, when supported; no folder mapping or changes to isolation. |
| Protected Hyper-V | Requires an eligible owned VM, Basic Session, network and selected integration disabled, and a disposable checkpoint; the verified C# observer is delivered on a read-only DVD. Manually run `Observer.exe --guest-lab` inside the guest and click Start watching. |
| Emergency shutdown | Request immediate power-off of the selected managed VM. |
| Automatic guest shutdown | Optional configurable file / ACL activity thresholds while the observer is running. |

> [!WARNING]
> This is a preview and **not a guaranteed malware containment boundary**. The observer is best-effort, can miss events or be interfered with, and is not an antivirus. Never run suspicious files on the host. Review Hyper-V settings and use isolated, disposable test systems. Guest disks are writable during normal operation; a reset does not prevent every possible attack or escape.

## Quick start

**Automatic Windows installation (Rust RC5):** choose a Hyper-V profile, set guest RAM, CPU and capacity, then click Download & install (also available in Tools). This downloads English Microsoft Evaluation ISO media, checks space and image metadata before creating a new VM, and starts guest-only Windows Setup. Historical links may expire. DVD boot key, TPM, edition and OOBE may require interaction. No host VHDX/ISO mounting; no host redirections or guest networking during setup. The current Windows 11 download records SHA-256 but has no independent pinned digest. The actual full installation is not tested in CI.

1. Download one **EXE** using the buttons above; no separate backend folder is needed.
2. Make sure your Windows edition supports the required Windows Sandbox or Hyper-V feature, with hardware virtualization enabled.
3. Choose a profile, configure resources and launch. The original Sandbox uses the host's Windows version.
4. For a separate Rust Windows profile, choose Auto-install ISO or Install from ISO. The new isolated VM boots Windows Setup without mounting any guest disk on the host. Press the DVD boot key if prompted, complete edition and account setup where required, check `winver`, shut down, then mark setup complete to eject both installer DVDs. Use Cancel preparation during preparation or Stop VM setup (explicit emergency power-off) after guest Setup starts. Incomplete files are preserved.
5. Use Basic Session (disable Allow enhanced session mode in Hyper-V Manager settings yourself, or explicitly approve the host-wide policy change when prompted; WSM first requires all VMs off and verifies the new policy. Decline to cancel. Restore the setting manually if needed). Run Hyper-V management operations as administrator when required. Windows 11 may require enabling virtual TPM for that VM in Hyper-V Manager, then pressing Start VM. No security or licensing bypass.

Image download availability and licensing vary. Windows Sandbox Manager does not ship Windows ISO files, activation keys or licenses.

> [!NOTE]
> The host disk budget is monitored while the launcher stays open; it is not a hard storage quota. Temporary downloads and installation can need additional space. Actual installed Windows disk use depends on the image. The executable is unsigned and may trigger Windows reputation warnings. Check its SHA-256 against the release before execution.

## Build from source

The host implementations live independently in this repository. Rust 3.3.0-rc.9 embeds the exact released C# 2.18 EXE for optional guest-only monitoring compatibility; it is not a separately installed backend. See [embedded observer provenance](Rust/embedded/README.md).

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

The Rust build uses native Windows APIs, WMI COM, WinHTTP and DISM for WIM research. The CI verifies the executable format, configuration, image parsing, compression/hashing, WMI and lazy tab creation, cancellation flags and profile target pinning. Native directory-change, TSV and Windows audit XML parsing tests pass. Embedded-observer SHA-256 and staging tests, unattended XML and helper ISO layout tests, VMMS diagnostic mapping tests, native directory-change and audit parsing tests pass. Generated answer-file and ISO layout self-tests pass. Full real-host Hyper-V setup, virtual DVD discovery, firmware boot and VHDX creation still need validation. Actual Sandbox guest observer launch, native audit setup and Hyper-V runtime tests are still pending. See [Rust runtime notes](ci/RUN_RUST.txt).

## Русский

**Windows Sandbox Manager** — лёгкий лаунчер оригинального Windows Sandbox и отдельных виртуальных машин Windows 10 LTSC 2019 / Windows 11 / Windows 11 21H2.

- Выбор системы, ОЗУ, процессоров, размера виртуального диска и сетевых настроек.
- Rust: установка Windows внутри Hyper-V из загрузочного ISO, без подключения VHDX/ISO к хосту. C# сохраняет прежний способ подготовки.
- Импорт VHDX, загрузка образов и сжатие дисков. В госте может требоваться выбор редакции и первичная настройка; после выключения подтвердите готовность и извлечение DVD.
- Malware LAB с журналами событий, аварийным отключением и настраиваемыми порогами.
- Анимации, темы, снег, Liquid Glass, переключение языков и полноэкранный режим.
- Автоматическое скачивание Windows Evaluation и установка внутри Hyper-V: выберите систему и нажмите «Скачать и установить». Проверка места и отмена до создания VM, без подключения диска к хосту. TPM, загрузка DVD и OOBE могут потребовать действий пользователя.
- Индикатор операций, отмена подготовки, остановка установки VM, диагностика Hyper-V, папка профиля и копирование ошибок.
- Готовый VHDX по доверенной HTTPS-ссылке и SHA-256 издателя: проверка образа, подготовка выключенной VM без ISO и без второй полной копии диска. Встроенных проверенных ссылок на готовые образы нет; первый запуск без сети до проверки Windows и отметки готовности.

**[Скачать Rust 3.3.0-rc.9](https://github.com/massedsandbox/WindowsSandboxManager/releases/download/v3.3.0-rc.9/WindowsSandboxManager_Rust_v3.3.0-rc.9.exe)** · **[Скачать C# 2.18](https://github.com/massedsandbox/WindowsSandboxManager/releases/download/v3.1/WindowsSandboxManager_CSharp_v2.18.exe)**

Rust — быстрый самостоятельный лаунчер, C# — альтернативная версия. В Rust встроен неизменённый наблюдатель C# 2.18 для запуска только внутри Sandbox; Smart App Control не отключается. Для наблюдения нажмите «Начать наблюдение» в госте. Логи остаются в госте, общей папки для записи нет. Релиз предварительный; полный запуск новой установки в Hyper-V ещё не проверен. Basic Session обязательна: если политика расширенного сеанса включена, лаунчер предлагает отключить её для всех VM только после явного подтверждения и проверки, что все VM выключены; настройку можно восстановить вручную. Для Windows 11 может потребоваться включить TPM в Hyper-V Manager. Отмена подготовки не удаляет старые данные. Malware LAB не гарантирует абсолютную изоляцию. Dynamic Base Lab не заменяет загрузочный VHDX.

---

<div align="center">

Made by [massed](https://github.com/massedsandbox) · [Report a bug or suggest a feature](https://github.com/massedsandbox/WindowsSandboxManager/issues)

Independent project — not affiliated with Microsoft.

</div>

### RC7 stability update

- Handles both WMI SAFEARRAY(BSTR) and SAFEARRAY(VARIANT) (8204), including strict element validation.
- Correct checkpoint deletion parameter, disabled automatic VM startup and corrected allocated-size checking.
- Explicit retry creates a new profile directory, preserving failed preparation files and any registered VM; all VMs must be off. Pinned ISO cache is reverified before reuse.
- New multi-size icon; Windows self-tests and UI smoke tests passed. Real Hyper-V installation remains unverified.

### RC8 boot update

- Installer DVD slot 1 first, guest disk second; the answer ISO is excluded from boot order. Existing pending setups can be resumed without downloading or creating a replacement disk.
- VMConnect is opened and its visible console checked before a four-second countdown to power-on. No setup success pop-up steals the DVD prompt focus; if the console cannot be verified, auto-start is skipped.
- Tools now links to selected Microsoft ISO and [Quick Create guidance](https://learn.microsoft.com/en-us/windows/msix/packaging-tool/quick-create-vm). This is not a verified direct VHDX for LTSC 2019 or Windows 11. Trusted publisher SHA-256 remains required for direct VHDX downloading.
- Windows CI self-tests and UI smoke tests passed; physical Hyper-V installation is not verified.

### RC9 – WSM Image Catalog

A separate lazy-loaded catalog tab holds local per-edition HTTPS sources and publisher SHA-256. Download and prepare a VM, download only, import, or build from the official ISO. An existing app-downloaded VHDX is rehashed before reuse. Export an owned ready offline standalone VHDX and checksum to a new private file; this explicitly makes an additional copy and never publishes Windows automatically. [Public image metadata](catalog/images.json) contains official ISO references only; no authorized ready-made Windows VHDX is hosted by WSM. Physical Hyper-V export and deployment remain unverified; Windows configuration and UI self-tests passed.
