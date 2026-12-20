# WSM Image Catalog

This public manifest contains metadata and Microsoft ISO references, **not Windows VHDX files**. No authorized ready-made VHDX URL is configured for these editions.

In the Rust launcher, choose WSM Image Catalog and one of the three editions. Save a trusted direct HTTPS URL (no query credentials) and SHA-256 from the authorized publisher, then download and prepare a powered-off VM. A previously downloaded app-owned VHDX can be reused after rechecking its complete SHA-256. Verify Windows build and license in the guest, mark setup complete only after shutting down.

For your own backup, install Windows inside Hyper-V, complete setup, shut down, and mark ready. Export your ready standalone VHDX and SHA-256 from the catalog. This is an explicit additional file copy; it may contain guest data. Upload only where you have permission and only if the license permits the intended distribution. WSM never uploads Windows disks automatically.

RC10 reads the public manifest **only on user request** via GitHub Pages, falling back to the same files under `main/docs/catalog` if Pages is unavailable. The launcher checks edition, x64, generation 2, exact byte count and SHA-256, rejects redirects for manifest requests, and asks before downloading/preparing a VM. An unavailable entry never starts a download. Local sources are still supported.

To publish a genuinely authorized ready VHDX, set that edition's `ready_vhdx` in `images.json` to an object containing `url` (stable direct HTTPS), `bytes` (exact file size), and `sha256` (publisher's 64-digit digest). Run `python ci/sync-catalog.py` and commit the manifest and generated `docs/catalog/*.txt` together. The site and launcher use these same tiny manifests. Do not publish personal guest files or images lacking distribution rights.

GitHub Pages publishes the main branch /docs folder. Keep the configured publishing source; no custom deployment workflow is needed. HTTPS, digest, standalone Hyper-V metadata, free-space and isolation checks are retained; no host virtual-disk mounting.


RC11 adds public MEGA single-file links (`https://mega.nz/file/…#…`) alongside stable direct HTTPS. Only share links intended for public use. The link contains a public file decryption key, not an account password or access token. Folder links, password-protected links, private sessions, HTTP, cross-host redirects, and quota bypass are not supported. Use the same `url`, exact `bytes`, and trusted publisher `sha256` fields; the catalog generator validates the link and normalizes the digest. The website shows a MEGA button only when an authorized ready entry exists. The native launcher decrypts in bounded chunks using Windows CNG AES-CTR, verifies the entire plaintext SHA-256, rechecks size and host budget, and uses the same standalone Hyper-V import. The launcher does not start background tools, send the public file key to MEGA, or mount the image on the host. Reconnects during a running transfer are limited; persisted resume after application exit is not implemented. Real MEGA single-file transfers still require live validation before release.

### RC13: Create VHDX without manually downloading ISO

In Rust choose the desired profile and click **Download & build VHDX**.
The English x64 Evaluation ISO is downloaded from Microsoft with a pinned SHA-256.
Windows 11 26H2 uses build 26300 and the Microsoft-published [KB5130867 checksum](https://support.microsoft.com/en-us/servicing/os/windows/docs/2026/09/verify-the-authenticity-of-a-windows-11-enterprise-evaluation-iso-file).
21H2 and LTSC 2019 historical links may expire. A changed hash fails closed.
The installation runs entirely inside a temporary Hyper-V VM (no mounted host disks),
with temporary KVP to confirm Sysprep and shutdown. Windows 11 requires 4 GiB RAM,
2 vCPU, a 64 GiB dynamic virtual disk, Secure Boot and vTPM. Native TPM configuration
is attempted; if the provider requires manual local protector provisioning, use the
VM Security settings when prompted. Encrypted guest disks are not exported.
Newly downloaded ISO files are removed after success; failed preparations and local
ISO files are preserved. The first boot of the generalized VHDX requires OOBE.
Only publish VHDX where the Windows license permits redistribution.

### RC15: My images (local catalog)

Use the separate My images tab for personal MEGA/HTTPS images. Existing v1 saved URLs migrate on next save. A v2 source TXT contains five newline-terminated fields: header, edition, URL, SHA-256 and optional exact byte count (0 means unknown). The website exports this TXT entirely within the browser. Import Source validates the selected edition, URL, hash and byte count, then asks before replacing a locally saved source. No personal link is published in public manifests. Download Only rechecks the hash and can reuse a cached file. Prepare VM uses a differencing disk over the verified cached VHDX and leaves the isolated VM powered off. Never merge or move an in-use base.
