#!/usr/bin/env bash
# Package one built desktop player into the archive a release publishes.
#
# Inputs (environment):
#   TARGET           Rust target triple the player was built for (required)
#   VERSION          Release version, without a leading "v" (required)
#   ARCHIVE          tar.gz (Linux, macOS) or zip (Windows); default tar.gz
#   CARGO_BUILD_DIR  Where cargo put the binary; default target/$TARGET/dist
#   GITHUB_ENV       When set, the archive name is appended to it for later steps.
#   GITHUB_OUTPUT    When set, the archive name is written there as the `file` output.
#
# Output: ./rufur-<version>-<target>.<archive>.
#   Windows  rufur.exe, README.md, LICENSE.md
#   Linux    rufur, README.md, LICENSE.md, rs.rufur.Rufur.desktop, rs.rufur.Rufur.svg
#   macOS    Rufur.app, README.md, LICENSE.md
#
# macOS gets a bundle rather than a bare binary because the name, the
# identifier, the version and the icon that Finder and LaunchServices show all
# come from Contents/Info.plist, and the icon comes from
# Contents/Resources/Rufur.icns. The version keys are filled in here from
# VERSION.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

target="${TARGET:?TARGET is required}"
version="${VERSION:?VERSION is required}"
archive="${ARCHIVE:-tar.gz}"

exe=""
macos=false
linux=false
case "${target}" in
    *windows*) exe=".exe" ;;
    *darwin*) macos=true ;;
    *linux*) linux=true ;;
esac

bin_dir="${CARGO_BUILD_DIR:-target/${target}/dist}"
if [ ! -d "${bin_dir}" ]; then
    # A build without --target writes to target/dist instead.
    bin_dir="target/dist"
fi

binary="${bin_dir}/ruffle_desktop${exe}"
if [ ! -f "${binary}" ]; then
    echo "package-desktop: no player at ${binary}" >&2
    exit 1
fi

stage="$(mktemp -d)"
trap 'rm -rf "${stage}"' EXIT

members=()
if [ "${macos}" = true ]; then
    for tool in iconutil python3; do
        if ! command -v "${tool}" >/dev/null 2>&1; then
            echo "package-desktop: ${tool} is needed to build Rufur.app for ${target}" >&2
            exit 1
        fi
    done
    app="${stage}/Rufur.app"
    mkdir -p "${app}/Contents/MacOS" "${app}/Contents/Resources"
    cp "${binary}" "${app}/Contents/MacOS/rufur"
    chmod +x "${app}/Contents/MacOS/rufur"
    cp "${repo_root}/desktop/packages/macOS/Contents/Info.plist" "${app}/Contents/Info.plist"
    # The plist in the tree carries no version; the bundle reports VERSION to
    # Finder and to the About panel through these two keys.
    python3 - "${app}/Contents/Info.plist" "${version}" <<'PY'
import plistlib
import sys

path, version = sys.argv[1], sys.argv[2]
with open(path, "rb") as handle:
    info = plistlib.load(handle)
info["CFBundleShortVersionString"] = version
info["CFBundleVersion"] = version
with open(path, "wb") as handle:
    plistlib.dump(info, handle)
PY
    iconutil -c icns \
        "${repo_root}/desktop/assets/Assets.xcassets/RufurMacIcon.iconset" \
        -o "${app}/Contents/Resources/Rufur.icns"
    if [ ! -s "${app}/Contents/Resources/Rufur.icns" ]; then
        echo "package-desktop: iconutil wrote no icon for ${target}" >&2
        exit 1
    fi
    members=("Rufur.app")
else
    cp "${binary}" "${stage}/rufur${exe}"
    chmod +x "${stage}/rufur${exe}"
    members=("rufur${exe}")
fi

if [ "${linux}" = true ]; then
    cp "${repo_root}/desktop/packages/linux/rs.rufur.Rufur.desktop" "${stage}/"
    cp "${repo_root}/desktop/packages/linux/rs.rufur.Rufur.svg" "${stage}/"
    members+=(rs.rufur.Rufur.desktop rs.rufur.Rufur.svg)
fi

cp "${repo_root}/README.md" "${stage}/README.md"
cp "${repo_root}/LICENSE.md" "${stage}/LICENSE.md"
members+=(README.md LICENSE.md)

package_file="rufur-${version}-${target}.${archive}"
package_path="${PWD}/${package_file}"
rm -f "${package_file}"

case "${archive}" in
    tar.gz)
        tar -czf "${package_path}" -C "${stage}" "${members[@]}"
        ;;
    zip)
        if command -v 7z >/dev/null 2>&1; then
            ( cd "${stage}" && 7z a -tzip -bd "${package_path}" "${members[@]}" >/dev/null )
        elif command -v zip >/dev/null 2>&1; then
            ( cd "${stage}" && zip -q -X "${package_path}" "${members[@]}" )
        else
            echo "package-desktop: need 7z or zip to build ${package_file}" >&2
            exit 1
        fi
        ;;
    *)
        echo "package-desktop: unknown archive type '${archive}'" >&2
        exit 1
        ;;
esac

if [ -n "${GITHUB_ENV:-}" ]; then
    echo "PACKAGE_FILE=${package_file}" >> "${GITHUB_ENV}"
fi
if [ -n "${GITHUB_OUTPUT:-}" ]; then
    echo "file=${package_file}" >> "${GITHUB_OUTPUT}"
fi

echo "packaged ${package_file}"
ls -l "${package_file}"
