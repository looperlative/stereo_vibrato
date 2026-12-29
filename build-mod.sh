#!/bin/bash
# Cross-compile the Stereo Vibrato for the LoopPad MOD device and package the LV2
# bundle as a tarball.
#
#   ./build-mod.sh                      # build + validate + write the tarball
#   ./build-mod.sh --deploy root@HOST   # ...and install it on a running device
#   ./build-mod.sh --clean
#
# WHY A TARBALL: the bundle goes on the DATA partition, not into the image.
# /data/mod/lv2 is the only writable directory in LV2_PATH - both S65modhost and
# S66modui export LV2_PATH="/usr/lib/lv2:/data/mod/lv2" - so a pedal can be added
# or replaced without reflashing, and it survives an A/B upgrade. It installs
# next to dm-Vibrato, not over it: URI, bundle and .so name are all different.
#
# THE RUST TOOLCHAIN IS BORROWED from LoopPad_Unified/plugins/build-plugins.sh,
# which bootstraps a pinned nightly with the aarch64 target into
# plugins/build/rust. The crates are not: vendor/ holds them (see
# .cargo/config.toml), so the build never touches the network or that tree's
# cargo registry. Run `plugins/build-plugins.sh dm-Vibrato` once if the toolchain
# is missing.
#
# THE LINKER IS THE ROOTFS gcc, not a generic aarch64 cross-gcc, so the .so is
# ABI-identical to the image by construction.

# Copyright (C) 2026 Robert Amstadt
# SPDX-License-Identifier: GPL-3.0-only

set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"

# Override if LoopPad_Unified lives elsewhere.
LOOPPAD_ROOT="${LOOPPAD_ROOT:-${HOME}/Sources/LoopPad_Unified}"
OUT="${LOOPPAD_ROOT}/Buildroot/build/output"
SYSROOT="${OUT}/staging"
CC="${OUT}/host/bin/aarch64-buildroot-linux-gnu-gcc"
STRIP="${OUT}/host/bin/aarch64-buildroot-linux-gnu-strip"

export RUSTUP_HOME="${LOOPPAD_ROOT}/plugins/build/rust/rustup"
CARGO="${LOOPPAD_ROOT}/plugins/build/rust/cargo/bin/cargo"
export PATH="${CARGO%/*}:${PATH}"             # cargo looks for rustc here
RUST_TOOLCHAIN="nightly-2026-08-08"
RUST_TARGET="aarch64-unknown-linux-gnu"

BUNDLE_NAME="stereo_vibrato.lv2"
SO_NAME="libstereo_vibrato.so"

WORK="${HERE}/build-mod"
STAGE="${WORK}/lv2"
BUNDLE="${STAGE}/${BUNDLE_NAME}"
TARBALL="${HERE}/stereo_vibrato-lv2-aarch64.tar.gz"
export CARGO_TARGET_DIR="${WORK}/target"
export CARGO_HOME="${WORK}/cargo-home"   # scratch; the crates are in vendor/

DEVICE_LV2_DIR="/data/mod/lv2"

die() { echo "ERROR: $*" >&2; exit 1; }

DEPLOY_HOST=""
while [ $# -gt 0 ]; do
    case "$1" in
        --deploy) [ $# -ge 2 ] || die "--deploy needs a user@host"; DEPLOY_HOST="$2"; shift 2 ;;
        --clean)  rm -rf "${WORK}" "${TARBALL}"; echo "cleaned"; exit 0 ;;
        -h|--help) sed -n '2,7p' "$0" | sed 's/^# \?//'; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

# --- preflight -------------------------------------------------------------
[ -x "${CC}" ]      || die "cross gcc not found: ${CC}
       Build the LoopPad rootfs first, or set LOOPPAD_ROOT."
[ -d "${SYSROOT}" ] || die "staging sysroot missing: ${SYSROOT}"
[ -x "${CARGO}" ]   || die "Rust toolchain not found at ${CARGO}
       Run ${LOOPPAD_ROOT}/plugins/build-plugins.sh dm-Vibrato once to bootstrap it."
command -v file >/dev/null || die "missing host tool: file"

# --- compile ---------------------------------------------------------------
# Run from HERE so cargo picks up .cargo/config.toml (release LTO).
# Rust's panic messages name the source file. The remap makes that a path inside
# this project instead of one on the build machine; strip does not remove it.
echo "Compiling ${SO_NAME} for ${RUST_TARGET} with ${RUST_TOOLCHAIN}..."
mkdir -p "${WORK}"
(cd "${HERE}" && env CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="${CC}" \
    CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=${HERE}=stereo_vibrato" \
    "${CARGO}" "+${RUST_TOOLCHAIN}" build --release --locked --offline \
        --target "${RUST_TARGET}" --manifest-path lv2/Cargo.toml) \
    >"${WORK}/cargo.log" 2>&1 \
    || { tail -40 "${WORK}/cargo.log" >&2; die "cargo build failed (full log: ${WORK}/cargo.log)"; }
ARTIFACT="${CARGO_TARGET_DIR}/${RUST_TARGET}/release/${SO_NAME}"
[ -f "${ARTIFACT}" ] || die "manifest.ttl wants ${SO_NAME}, cargo did not produce it"

# --- assemble the bundle ---------------------------------------------------
rm -rf "${STAGE}"
mkdir -p "${BUNDLE}"
# ${ARTIFACT} keeps its symbols, for reading a crash report.
"${STRIP}" --strip-unneeded -o "${BUNDLE}/${SO_NAME}" "${ARTIFACT}"
chmod 644 "${BUNDLE}/${SO_NAME}"
install -m 644 "${HERE}/manifest.ttl"     "${BUNDLE}/manifest.ttl"
install -m 644 "${HERE}/stereo_vibrato.ttl"   "${BUNDLE}/stereo_vibrato.ttl"
install -m 644 "${HERE}/modgui.ttl"       "${BUNDLE}/modgui.ttl"
cp -r "${HERE}/modgui" "${BUNDLE}/modgui"
chmod -R a+rX "${BUNDLE}/modgui"
# The GPL asks for its text to go along with the program. The credits and the
# licenses of the Rust libraries inside the .so go with it too.
install -m 644 "${HERE}/LICENSE"     "${BUNDLE}/LICENSE"
install -m 644 "${HERE}/CREDITS.txt" "${BUNDLE}/CREDITS.txt"
cp -r "${HERE}/licenses" "${BUNDLE}/licenses"
chmod -R a+rX "${BUNDLE}/licenses"

# --- gate ------------------------------------------------------------------
# A host-arch .so and a missing modgui are both silent at build time and only
# show up on the device as a missing plugin / generic sliders.
echo
arch="$(file -b "${BUNDLE}/${SO_NAME}" | grep -o 'ARM aarch64' || echo 'NOT-aarch64')"
if [ -d "${BUNDLE}/modgui" ] && [ -f "${BUNDLE}/modgui.ttl" ]; then gui=yes; else gui=NO; fi
uri="$(grep -v '^@prefix' "${BUNDLE}/manifest.ttl" \
       | grep -o '<https\?://[^>]*>' | head -1 | tr -d '<>')"

printf '  %-24s %-11s %-7s %s\n' bundle arch modgui uri
printf '  %-24s %-11s %-7s %s\n' "${BUNDLE_NAME}" "${arch}" "${gui}" "${uri}"

[ "${arch}" = "ARM aarch64" ] || die "wrong architecture - is ${CC} the rootfs compiler?"
# The compiler can leave the build machine's folder names in the .so.
if LC_ALL=C grep -aqF -e "${HERE}/" -e "${LOOPPAD_ROOT}/" "${BUNDLE}/${SO_NAME}"; then
    die "${SO_NAME} contains folder names of this computer"
fi
[ "${gui}" = yes ]            || die "bundle has no modgui - mod-ui would render generic sliders"
[ -n "${uri}" ]               || die "no plugin URI in manifest.ttl"

# Load the bundle with lilv, as mod-host and mod-ui each do at process start.
echo
if command -v python3 >/dev/null; then
    python3 "${HERE}/tools/verify-bundle.py" "${BUNDLE}" \
        || die "the bundle did not pass lilv verification"
else
    echo "  lilv verification: skipped (no python3 on PATH)"
fi
echo

if command -v sord_validate >/dev/null && command -v lv2_validate >/dev/null; then
    if lv2_validate "${BUNDLE}"/*.ttl >"${WORK}/validate.log" 2>&1; then
        echo "  lv2_validate: ok"
    else
        echo "  lv2_validate: FAILED" >&2
        sed 's/^/    /' "${WORK}/validate.log" >&2
        die "the bundle's Turtle did not validate"
    fi
else
    echo "  lv2_validate: skipped (sord_validate not installed - apt install lv2-dev serdi sordi)"
fi

# The device only has libc/libm/libgcc_s/libstdc++; anything else will not resolve.
echo
echo "  Shared library needs:"
"${OUT}/host/bin/aarch64-buildroot-linux-gnu-objdump" -p "${BUNDLE}/${SO_NAME}" \
    | awk '/NEEDED/ {print "    " $2}'

# --- package ---------------------------------------------------------------
# Owned by root in the archive. The first entry is "./", so unpacking as root on
# the device would otherwise hand /data/mod/lv2 itself to the build user's uid.
tar czf "${TARBALL}" --owner=0 --group=0 --numeric-owner -C "${STAGE}" .
echo
echo "  ${TARBALL##*/}  ($(du -h "${TARBALL}" | cut -f1))"

# --- deploy ----------------------------------------------------------------
# Untar over the top; never rm -rf the target. mod-ui writes user presets into
# /data/mod/lv2 as new bundles, so wiping it would destroy them.
if [ -n "${DEPLOY_HOST}" ]; then
    echo
    echo "Deploying to ${DEPLOY_HOST}:${DEVICE_LV2_DIR} ..."
    ssh -n "${DEPLOY_HOST}" "mkdir -p ${DEVICE_LV2_DIR}"
    # BusyBox tar on the device has no -z, hence the separate gzip.
    ssh "${DEPLOY_HOST}" "gzip -dc | tar xf - -C ${DEVICE_LV2_DIR}" < "${TARBALL}"
    echo "  installed ${DEVICE_LV2_DIR}/${BUNDLE_NAME}"
    echo
    echo "Restart both services so they rescan - mod-host FIRST, because S66modui"
    echo "refuses to start while mod-host is down:"
    echo
    echo "    ssh ${DEPLOY_HOST} '/etc/init.d/S65modhost restart && /etc/init.d/S66modui restart'"
else
    echo
    echo "Install on the device with:  ./build-mod.sh --deploy root@HOST"
fi
