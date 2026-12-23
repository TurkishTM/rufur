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
# Output: ./rufur-<version>-<target>.<archive>, flat (no directory inside).
set -euo pipefail

target="${TARGET:?TARGET is required}"
version="${VERSION:?VERSION is required}"
archive="${ARCHIVE:-tar.gz}"

exe=""
case "${target}" in
    *windows*) exe=".exe" ;;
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

cp "${binary}" "${stage}/rufur${exe}"
cp README.md "${stage}/README.md"
cp LICENSE.md "${stage}/LICENSE.md"
chmod +x "${stage}/rufur${exe}"

package_file="rufur-${version}-${target}.${archive}"
package_path="${PWD}/${package_file}"
rm -f "${package_file}"

members=("rufur${exe}" README.md LICENSE.md)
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
