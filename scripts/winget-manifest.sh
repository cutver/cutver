#!/usr/bin/env bash
# The winget manifests, generated from the sums the release already publishes.
#
# Usage: bash scripts/winget-manifest.sh <tag> <dist-dir> <out-dir>
#
# T1 of odd/tasks/winget-manifest-without-a-release.md (S1, S2): the manifest is a derived artifact,
# so one generator writes it and two callers run it — `Publish the winget manifest` in
# `.github/workflows/release.yml` and the dispatch-only `.github/workflows/winget-resubmit.yml`. A
# manifest repaired by hand can therefore never diverge from the one the next release writes.
#
# Reads `<dist-dir>/SHA256SUMS`, the same file the Homebrew and Scoop steps read (S4 of
# odd/tasks/winget-package.md), so a manifest can never describe an archive the release does not
# carry, and writes the three files `microsoft/winget-pkgs` requires — the version, the `en-US`
# locale and the installer — into `<out-dir>`.
#
# The three files are pinned by tests/release_pipeline_contract.rs: `microsoft/winget-pkgs`
# validates every field on the other side of a pull request this repository cannot re-run, so a
# field that drifted would be discovered by a moderator days later.
#
# bash + coreutils only (no new dependency), and POSIX-safe arithmetic-free shell, so the same
# script runs on the Actions runner and on a Windows host through Git Bash.

set -euo pipefail

TAG="${1:-}"
DIST="${2:-}"
OUT="${3:-}"

if [ -z "$TAG" ] || [ -z "$DIST" ] || [ -z "$OUT" ]; then
  echo "::error::usage: bash scripts/winget-manifest.sh <tag> <dist-dir> <out-dir>" >&2
  exit 2
fi

VERSION="${TAG#cutver-v}"
VERSION="${VERSION#v}"
ID="cutver.cutver"
BASE="https://github.com/cutver/cutver/releases/download/${TAG}"
NOTES="https://github.com/cutver/cutver/releases/tag/${TAG}"
WIN_X64="cutver-plugins-${VERSION}-windows-x86_64"
WIN_ARM="cutver-plugins-${VERSION}-windows-arm64"

# S4: the same sums the Scoop step reads. A manifest whose hash came from anywhere else would
# describe a file the release does not carry. `|| true` keeps a missing sum reachable: under this
# script's own `-e` the assignment would abort before the `::error::` below, which is the only line
# that says what is missing.
SHA_WIN_X64=$(grep "cutver-plugins-${VERSION}-windows-x86_64.zip" "${DIST}/SHA256SUMS" | awk '{print $1}' || true)
SHA_WIN_ARM=$(grep "cutver-plugins-${VERSION}-windows-arm64.zip" "${DIST}/SHA256SUMS" | awk '{print $1}' || true)

# One message per architecture, naming the archive whose sum is absent: a bare "sums missing" sends
# whoever reads the run to the wrong file, and this is the failure a hand-run dispatch hits first.
if [ -z "$SHA_WIN_X64" ]; then
  echo "::error::Failed to resolve the SHA-256 sum of ${WIN_X64}.zip for the winget manifest: ${DIST}/SHA256SUMS does not list it" >&2
  exit 1
fi
if [ -z "$SHA_WIN_ARM" ]; then
  echo "::error::Failed to resolve the SHA-256 sum of ${WIN_ARM}.zip for the winget manifest: ${DIST}/SHA256SUMS does not list it" >&2
  exit 1
fi

mkdir -p "$OUT"

# microsoft/winget-pkgs prohibits the singleton manifest, so a new version is always three files:
# the version, the default locale and the installer.
#
# The first line of each file is the schema header the validation pipeline requires
# (`SchemaHeaderNotFound` when absent): one per ManifestType, matching ManifestVersion. It is
# written as `\$schema` because these heredocs are unquoted, and an unescaped `$schema` would expand
# to an empty variable and quietly emit `=https://…`.
cat <<EOF > "$OUT/${ID}.yaml"
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.version.1.28.0.schema.json
PackageIdentifier: ${ID}
PackageVersion: ${VERSION}
DefaultLocale: en-US
ManifestType: version
ManifestVersion: 1.28.0
EOF

# `LicenseUrl` is the raw file at this release's own tag, not the `/blob/main/` page:
# `microsoft/winget-pkgs#493285` was labelled `URL-Validation-Error` because the blob page answered
# 503 to the validator, and a page at `main` also describes whatever the branch holds now rather
# than the release the manifest describes.
cat <<EOF > "$OUT/${ID}.locale.en-US.yaml"
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.defaultLocale.1.28.0.schema.json
PackageIdentifier: ${ID}
PackageVersion: ${VERSION}
PackageLocale: en-US
Publisher: Cutver
PublisherUrl: https://github.com/cutver
PublisherSupportUrl: https://github.com/cutver/cutver/issues
PackageName: Cutver
PackageUrl: https://github.com/cutver/cutver
License: MIT
LicenseUrl: https://raw.githubusercontent.com/cutver/cutver/${TAG}/LICENSE
ShortDescription: Cut a release. Bump SemVer. Every project, every language.
Moniker: cutver
Tags:
  - cli
  - release
  - semver
  - changelog
ReleaseNotesUrl: ${NOTES}
ManifestType: defaultLocale
ManifestVersion: 1.28.0
EOF

# InstallerType names the archive and NestedInstallerType names what the archive holds: a portable
# cutver.exe inside a directory, so RelativeFilePath carries the directory and the backslash
# separator winget's own merged manifests use. Each architecture carries its own archive and its own
# sum: swapping them installs a binary whose hash does not match.
cat <<EOF > "$OUT/${ID}.installer.yaml"
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.installer.1.28.0.schema.json
PackageIdentifier: ${ID}
PackageVersion: ${VERSION}
InstallerType: zip
Installers:
  - Architecture: x64
    NestedInstallerType: portable
    NestedInstallerFiles:
      - RelativeFilePath: ${WIN_X64}\cutver.exe
        PortableCommandAlias: cutver
      - RelativeFilePath: ${WIN_X64}\cutver-mcp.exe
        PortableCommandAlias: cutver-mcp
    InstallerUrl: ${BASE}/${WIN_X64}.zip
    InstallerSha256: ${SHA_WIN_X64}
  - Architecture: arm64
    NestedInstallerType: portable
    NestedInstallerFiles:
      - RelativeFilePath: ${WIN_ARM}\cutver.exe
        PortableCommandAlias: cutver
      - RelativeFilePath: ${WIN_ARM}\cutver-mcp.exe
        PortableCommandAlias: cutver-mcp
    InstallerUrl: ${BASE}/${WIN_ARM}.zip
    InstallerSha256: ${SHA_WIN_ARM}
ManifestType: installer
ManifestVersion: 1.28.0
EOF

echo "Wrote ${ID} ${VERSION} manifests to ${OUT}."
