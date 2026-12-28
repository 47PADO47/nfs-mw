# Windows releases

[Draft Windows release](../.github/workflows/release-windows.yml) runs only in **47PADO47/nfs-mw**.
Start it manually with a version
such as `v1.2.3`, or push a matching version tag. It builds the native renderer and the
launcher from the same commit, assembles one ZIP and creates a **draft**. The build job has read
access. Only the job that creates the draft has write access. Review the files, notices and changes
before publishing. Pick a stable, increasing version and check the target revision.

[The packager](../tools/release_windows.py) reads only the two executables, the project's MIT and
Apache-2.0 licences, NOTICE and the two SIL Open Font licences appended to NOTICE. It ignores
everything else in the build directory. It writes a flat `nfsmw-windows-x64.zip` with these five
files and `release.json`. The latter contains the stable version without its v prefix, the full
Git revision, and each payload file's name, byte size and SHA-256. The launcher reads the installed
version from this file. No local build settings, private paths or test labels belong in the package.

## Runtime libraries

This package uses Vulkan. It does not redistribute optional graphics DLLs. Systems without a suitable
Vulkan driver cannot use this package. The omissions are deliberate.

- [Streamline 2.14.16](https://github.com/NVIDIA-RTX/Streamline/releases/tag/v2.14.16)
  has a [permissive core licence](https://github.com/NVIDIA-RTX/Streamline/blob/v2.14.16/license.txt)
  with a notice requirement. The SDK also ships separate `nvngx_dlss.license.txt` and
  `reflex.license.txt` agreements. The [RTX terms](https://github.com/NVIDIA/DLSS/blob/main/LICENSE.txt)
  and the Reflex distribution terms require protections for the vendor and restrict redistribution.
  The project has no end-user agreement implementing those conditions. Leave out the entire optional
  group, including the otherwise unused core and plugins. That covers `sl.interposer.dll`,
  `sl.common.dll`, `sl.dlss.dll`, `sl.dlss_g.dll`, `sl.dlss_d.dll`, `sl.pcl.dll`, `sl.reflex.dll`,
  `nvngx_dlss.dll`, `nvngx_dlssd.dll`, `nvngx_dlssg.dll` and `NvLowLatencyVk.dll`. The workflow
  disables [native DLSS](native-dlss.md), including frame generation and Reflex.
- [Microsoft's Windows DXC binary distribution](https://github.com/microsoft/DirectXShaderCompiler/releases/tag/v1.10.2611)
  includes `LICENSE-MS.txt`, `LICENSE-LLVM.txt` and `LICENCE-MIT.txt`. The Microsoft terms for
  distributable code require identified binaries, protective terms for downstream users and
  distributors, and indemnification. The reviewed archive does not identify a separate list of
  redistributables. Leave out both `dxcompiler.dll` and the signed `dxil.dll` validator.
  The open-source compiler licence alone cannot establish permission for the entire binary pair.
  Without these files the game skips Direct3D 12.

Recheck the terms for any SDK change. Adding third-party binaries also requires updating the
package allowlist, file validation, notices and upgrade and rollback compatibility.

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
