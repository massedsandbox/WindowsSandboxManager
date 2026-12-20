WSM Rust 3.0 independent preview. Native Win32 + WMI COM + Virtdisk + WinHTTP.
No CSharp backend. Build ci/build-rust.cmd on Windows with Rust MSVC.
See ci/RUN_RUST.txt for limitations and runtime requirements.

Release candidate: preparation cancellation is visible on every tab; the VM profile is pinned while a worker runs. After guest setup starts, the Windows profile offers Stop VM setup (explicit emergency power-off, files preserved). Tools has read-only Hyper-V readiness and selected VM folder; Settings copies last operation and error. Physical Hyper-V setup remains unverified. No changes to C# or host disk mounting policy.

Ready-made VHDX: choose a Windows profile, Get ready-made VHDX, enter a trusted direct HTTPS URL and publisher SHA-256, then Download & prepare VM (requires explicit UAC). No built-in official VHDX URLs are verified for these profiles. Checks declared size, disk reserve, signature and SHA-256, rejects cross-publisher redirects, validates standalone VHDX metadata through Hyper-V and moves the downloaded file (no multi-GiB duplicate, no host mount). VM remains off; first launch before marking ready uses network and selected integration disabled. Verify architecture, Windows edition/build and licensing inside guest; Gen 2/UEFI x64 media and virtual TPM for Windows 11 required. Existing profiles never overwritten. Partial downloads are removed, verified downloads and incomplete profiles preserved on later failure. Hash verification can now be cancelled. Fixed and dynamic images keep their original capacity; the monitored host budget is not a hard quota.

RC3: per-button hover transitions and guaranteed final repaint after quick mouse movement; all fade states cleared on tab changes, focus loss and animation toggle. A single timer runs only while fades are active. Other VM features unchanged.

RC4: window background clips child controls; navigation animation invalidates only the previous and current sidebar accent rectangles. Tab visibility and child layout repaints are queued without synchronous per-window redraws. Regression smoke test checks the actual Win32 update region and child visibility. Other VM features unchanged.

RC5: Download & install automatically is accessible from the VM and Tools tabs without entering a URL or hash. Microsoft Evaluation English ISO, preflight Hyper-V and deployment reserve before creating any profile, bounded HTTPS transfer (Microsoft hosts only), optical image signature and existing pinned historical digests checked; current Windows 11 follows Microsoft's evaluation link, records SHA-256 but has no independent pinned digest. Download failures leave no VM profile; cancel removes partial download. Installation uses read-only DVD media and a new VHDX inside Hyper-V, with no host mounting or redirection. Setup/OOBE, DVD boot prompt, TPM and edition selection may need guest/user interaction. No Hyper-V live installation tested; historical links may be unavailable. Existing profile and C# unchanged.

RC6: Enhanced Session host policy is checked before install/start. If enabled, WSM offers an explicit default-No confirmation to disable the HOST-WIDE setting using Hyper-V WMI. It first verifies the VM inventory and requires all VMs off; declines, errors, or unverified state block the operation without bypass. Re-read policy before launch/connect and during installation monitoring. This is not a per-VM setting; re-enable manually in Hyper-V Manager if needed. No other host settings changed, no host disk mounting. No live WMI policy change tested by CI.

RC7: Fix WMI SAFEARRAY(VARIANT) type 8204 and BSTR arrays, validate every returned element and bounds; correct Hyper-V checkpoint destruction parameter, disable automatic VM startup, and correct allocated-size error checking. With explicit confirmation and all VMs off, failed preparations can be retried using a new profile directory while preserving the original files and any registered VM. Previously downloaded pinned ISO images are reused only after full size/hash/signature verification. New multi-resolution application icon, verified resource loading in the Windows self-test. Host disk isolation unchanged; physical Hyper-V guest installation remains unverified. C# version unchanged.

RC8: Setup firmware selects verified installer DVD slot 1 first, disk second, never answer.iso. Before requesting power-on, VMConnect is launched for the owned VM and the worker waits for a visible matching console, then counts down four seconds. If the console cannot be verified, auto-start is skipped; start in VMConnect manually. No success message box steals focus during DVD boot. After the first reboot do not press a DVD boot key. Existing pending setups can resume without rebuilding or redownloading. Tools includes a direct Microsoft historical/current ISO link and Microsoft Quick Create documentation for a separate ready-made environment, not a direct VHDX for the selected release. No verified prebuilt VHDX URLs for the requested editions; trusted HTTPS and publisher SHA-256 still required. Physical VM boot unverified, C# unchanged.

RC9: WSM Image Catalog is a lazy-loaded eighth tab with independent local per-edition HTTPS URL and SHA-256, download-and-prepare, download-only, import, and official ISO setup. No bundled or hosted Windows VHDX; public catalog/images.json contains metadata and official ISO references only. Stable saved URLs reject query credentials. Reuse a previously downloaded app-owned VHDX only after checking its complete SHA-256, then move the file into a new approved profile without copying. Export a ready, powered-off, standalone owned base with no checkpoint/parent/maintenance state to a new user-selected VHDX, streaming SHA-256 in 1 MiB chunks, cancellation, free-space reserve and no source modifications or auto upload. Export is an explicit additional copy and can include guest personal data. Host disk isolation unchanged; no physical Hyper-V test. C# unchanged.

RC10: Get VHDX from website checks a per-edition 8 KiB bounded HTTPS manifest on WSM GitHub Pages on demand; if the request fails, checks the same repository manifest at raw.githubusercontent.com. No redirects for manifest requests. Exact edition, x64, Gen 2, ready status, byte count and trusted publisher SHA-256 are required. If unavailable, no download or VM creation. Available metadata fills URL/hash and asks for VM preparation approval. Checks size and hash during existing streaming import; no host disk mount, no duplicate base, no guest startup. If UAC is required, repeat the site button in the elevated window. Actual ready VHDX URLs must be supplied by an authorized distributor; no Windows image hosted. C# unchanged.

RC11: Experimental native MEGA public-file VHDX support. No MEGAcmd, external backend or new dependencies. Fixed official HTTPS API, strict MEGA storage host allowlist, capped metadata, Windows CNG AES-CTR in bounded buffers, full publisher SHA-256 on the decrypted image, exact size and disk reserve, no host mount. Up to two reconnects at the completed byte offset during the same operation, no quota bypass, cancel/failed partial cleanup; no persisted resume. No Windows images hosted. Live MEGA transfer and physical Hyper-V import not verified. Self-test includes NIST AES-CTR known-answer vector, split read, public-link and response parsing. C# unchanged.

RC12 experimental WSM Image Builder (KVP)
Catalog -> Windows 10 LTSC 2019 -> Build VHDX • KVP. Select the pinned
Microsoft English x64 LTSC 2019 Evaluation ISO and a NEW output VHDX path
on a fixed NTFS/ReFS disk. No host disk mounting, network, file shares, or
clipboard/device redirection. Existing profiles are unchanged. A new
VM is created on the destination volume; setup uses read-only DVDs.
KVP is enabled temporarily ONLY in this trusted installer, never LAB.
Guest script checks edition/build, runs Sysprep /generalize /oobe /quit,
checks Windows image state, sends the per-build completion token and shuts
down. No credentials or activation bypass. After proof and off-state, KVP
is disabled, the DVDs are removed, dynamic VHDX compacted and detached;
the original is renamed (not copied) to the chosen output and hashed.
First boot requires OOBE. No exact size guarantee: setup reserve is about
22 GiB for LTSC with 2 GiB RAM; the image may exceed 10 GiB. If the DVD
keyboard method fails, press Space inside VMConnect. If cancelled, stop
only the builder VM, disable KVP, preserve diagnostic files. If WSM is
forcibly killed or the host crashes, open Hyper-V Manager, power off
the exact temporary VM and disable Data Exchange in its Integration
Services before any further use; incomplete images must not be uploaded.
The destination folder is opened on success. Licensing: private use or
redistribution only where authorized; no automatic public MEGA upload.
Windows 11 automatic builder not yet supported (TPM/media validation).

RC13: automatic ISO download + KVP builder for all three profiles
Catalog -> Download & build VHDX -> Yes (automatic ISO download), No
(select pinned local ISO). Windows 10 LTSC 2019, Windows 11 21H2 and 26H2
Microsoft Evaluation English x64 (26H2 build 26300, KB5130867 hash).
The download is on the output volume, with reserve and SHA-256 checks.
A new temporary ISO is deleted after successful export; local files and
prior caches are preserved. Windows 11 requires 4096 MiB RAM, 2 vCPU,
64 GiB guest capacity, Secure Boot, vTPM. Native WMI security configuration
is attempted only on the owned VM; if a local key protector is needed,
Hyper-V Manager is opened and the launcher waits for TPM confirmation.
No requirement bypass, no change to host TPM/BitLocker; guest disks must
be fully decrypted for export. No new launcher dependency. Compilation
and static tests cannot establish full Hyper-V guest compatibility.
