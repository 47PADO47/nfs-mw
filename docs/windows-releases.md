# Windows releases

[Draft Windows release](../.github/workflows/release-windows.yml) runs only in **47PADO47/nfs-mw**.
Start it manually with a version
such as `v1.2.3`, or push a matching version tag. It builds the native renderer and the
launcher from the same commit, assembles one ZIP and creates a **draft**. The build job has read
access. Only the job that creates the draft has write access. Review the files, notices and changes
before publishing. Pick a stable, increasing version and check the target revision.

[The packager](../tools/release_windows.py) reads only the two executables, the project's MIT and
Apache-2.0 licences, NOTICE and the Streamline header notice, two SIL Open Font notices and the license texts of the Rust crates appended to it. It ignores
everything else in the build directory. It writes a flat `nfsmw-windows-x64.zip` with these five
files and `release.json`. The latter contains the stable version without its v prefix, the full
Git revision, and each payload file's name, byte size and SHA-256. The launcher reads the installed
version from this file. No local build settings, private paths or test labels belong in the package.

The release build links the Visual C++ runtime into both programs (`+crt-static`), because a clean
Windows does not have it. The packager refuses a program that still imports it.

## Optional graphics files

The workflow builds the [native bridge](native-dlss.md) with `native-dlss`. The build step
[downloads](../tools/streamline_headers.py) the official Streamline archive, checks the length
and SHA-256 from the [same pins as the launcher](../crates/nfsmw-launcher/src/vendor/pins.json)
and extracts only build headers. It excludes the separate Nsight Perf header. The bridge
loads the runtime dynamically. The public ZIP contains no vendor DLL, SDK archive or headers.

The optional downloads come from the vendors on GitHub. No vendor request happens on startup.
**Read license terms** retrieves only the license entries. **Accept licenses and download**
requests the files for the player's own Windows installation. Skipping or cancelling leaves
the game playable on Vulkan. Remove the files on the same Settings page.

- **NVIDIA DLSS and NVIDIA Reflex** appears on Your screen and in Settings for an RTX card.
  Unknown hardware gets the Settings option only. The launcher checks all adapters, including
  a discrete GPU on a laptop. A complete copy alongside the game takes precedence.
- **Direct3D 12 files** appears by Graphics system under Advanced graphics. The player's
  selection of graphics API stays unchanged.
- **AMD FSR 4** appears on Your screen, in Settings and by Upscaler under Advanced graphics for a
  Radeon. It fetches AMD's two signed DLLs and licence from the FidelityFX SDK, at a fixed commit,
  and the Direct3D 12 files with them when those are missing. AMD publishes these as single files,
  so each is downloaded whole and checked by size and SHA-256. Play sets `FIDELITYFX_PLUGIN_DIR`
  for the game. The settings stay as they are; the player chooses FSR 4 or Auto as the upscaler.
- For the NVIDIA and Microsoft sets the launcher first requests the compressed ranges for the pinned files, checks the returned
  offsets and decoded sizes and verifies each file's SHA-256. A server without range support
  requires the full ZIP. In that case the launcher checks its exact size and SHA-256 before
  extracting the same files. All downloaded DLLs must also pass Windows Authenticode and the
  publisher check.
  Only HTTPS from GitHub with at most one redirect to its release asset host is allowed.
- Verified files are installed together under a version-specific `.nfsmw-graphics` subfolder.
  Play checks the file list and hashes and sets `STREAMLINE_PLUGIN_DIR` and the DLL search
  path only for the child process. An older version stays separate for rollback. Neither
  the updater nor Go back manages these folders. Start through the launcher to use them.
- With the game's Auto upscaler, a supported RTX device can switch to DLSS at the next
  start. Without DLSS the game can select FSR 3 if supported. The launcher never overwrites
  an explicit upscaler choice.

## Vendor terms and attribution

**NVIDIA DLSS and NVIDIA Reflex via NVIDIA Streamline.** The
[Streamline licence](https://github.com/NVIDIA-RTX/Streamline/blob/v2.14.16/license.txt)
requires the copyright and permission notice for included code. The Windows NOTICE includes
the [header notice](streamline-header-notice.md), the NVIDIA source notice and the credit above.
The launcher names the features in setup and Settings and includes the credit under Updates.
The README and the game's Windows native DLSS credit roll also carry it. There are no NVIDIA
logos, no new splash branding and no separate About box.

The agreements reviewed are the copies in the
[2.14.16 archive](https://github.com/NVIDIA-RTX/Streamline/releases/tag/v2.14.16).
The launcher retains `license.txt` as `streamline.license.txt`, plus
`bin/x64/nvngx_dlss.license.txt` and `bin/x64/reflex.license.txt`.
The SDK agreements grant installation and use subject to their terms. Redistribution is
a separate grant with downstream requirements. The project does not host or redistribute
the runtime. The launcher takes only the production files `sl.interposer.dll`, `sl.common.dll`,
`sl.dlss.dll`, `sl.dlss_g.dll`, `sl.dlss_d.dll`, `sl.pcl.dll`, `sl.reflex.dll`,
`nvngx_dlss.dll`, `nvngx_dlssd.dll`, `nvngx_dlssg.dll` and `NvLowLatencyVk.dll`.

The [RTX supplement](https://github.com/NVIDIA/DLSS/blob/main/LICENSE.txt) in the pinned
archive (March 14, 2024) covers more than redistribution. Sections 7.1(b) and 7.2(c)
call for attribution and NVIDIA marks on splash screens, in any About box and in game
credits for applications incorporating DLSS or NGX, with proposed mark uses submitted
at least two weeks ahead for prior written approval. Silence is not approval.
Section 4 calls for [notice before commercial release](https://developer.nvidia.com/sw-notification).
Section 6 covers over-the-air updates and timely attention to material integration issues.
The Reflex supplement section 3.1 requires NVIDIA Reflex attribution under its UI guidelines.
Both supplements limit the relevant functionality to NVIDIA GPU systems.

The text-only approach follows examples from
[Pinyon Shift](https://github.com/arcanite24/pinyon-shift/blob/main/docs/LEGAL.md) and
[ryGT7](https://github.com/RyGT-Team/rygt7/blob/main/plugins/dlss/README.md).
Pinyon Shift reports agreement with NVIDIA for its own implementation. That approval does
not cover this project. A player accepting the SDK terms does not establish approval of
this game's attribution. The maintainers must assess how these clauses apply to this
Streamline integration and decide whether to seek NVIDIA's written confirmation.

[Microsoft DXC v1.10.2611](https://github.com/microsoft/DirectXShaderCompiler/releases/tag/v1.10.2611)
includes a Windows installation and use grant and separate conditions for redistribution.
The player receives `dxcompiler.dll`, `dxil.dll`, `LICENSE-MS.txt`, `LICENSE-LLVM.txt` and
`LICENCE-MIT.txt` from Microsoft. The public ZIP contains none of those files.
Recheck the agreements, binary signatures, hashes, byte offsets and bridge compatibility
on every SDK change.

## What the launcher trusts

The launcher reads the latest published stable release from the official GitHub repository.
A draft, a prerelease, an older or equal version, or a release without the Windows asset does not
offer an update. A missing SHA-256 prevents the download. The launcher constructs the HTTPS URL
itself and allows one redirect to GitHub's release asset host. The
[asset digest](https://docs.github.com/en/rest/releases/assets) and size protect the ZIP against
corruption or substitution in transit. The repository and GitHub remain trusted publishers.
This check provides no independent code signature.

The launcher enforces limits of 512 MiB for the ZIP or any single file, 1 GiB for all payloads
and 64 KiB for the manifest. Extra paths, duplicate names, links, encrypted entries and changes
to an installed file fail verification. Download and extraction happen in a fresh directory
beside the installation. No program from the archive runs during validation.

The existing launcher starts a verified copy of itself from the backup and closes. That helper
checks for a running game, writes an update record and replaces only the listed files, with the
launcher last. It waits for the new window to initialise and restores the verified backup on
startup failure. After an interruption the next launcher verifies the complete package or restores
the old files before enabling Play. The backup remains available under Updates until the next
successful swap. Do not remove hidden update folders during an update.
