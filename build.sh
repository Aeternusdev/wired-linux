#!/usr/bin/env bash
# Builds the Wired live ISO (BIOS + UEFI) and the linux-wired / wired-base packages.
#
# Host: Arch Linux (pacman, makepkg, repo-add). Packages: "Building from source" in README.md.
#
#   ./build.sh                build -> out/wired-linux-<version>.iso
#   ./build.sh run            build, then boot in QEMU
#   ./build.sh publish        sign, index and upload the packages in out/arch (repo/publish.sh)
#   ./build.sh release        upload the ISO with signed SHA256SUMS, notes and latest.json to R2, tag
#
# Env:
#   KERNEL_REV=2              one-off linux-wired revision (normally kernel/revisions)
#   BASE_REV=2                one-off wired-base revision (normally packages/wired-base/revisions)
#   LINUX_FIRMWARE=20261110   linux-firmware tag; default latest
#   MIRROR=...               Arch mirror for the live system's packages
set -euo pipefail

cd "$(dirname "$(readlink -f "$0")")"
ROOT=$PWD
. overlay/etc/os-release
CODENAME=$(printf '%s' "${VERSION_CODENAME:?}" | sed 's/^./\U&/')
VERSION="$VERSION_ID ($CODENAME)"
PRETTY_NAME="$NAME $VERSION"     # only VERSION_ID (and VERSION_CODENAME) need bumping in overlay/etc/os-release
ISO="$ROOT/out/wired-linux-${VERSION_ID}.iso"
WORK="$ROOT/work"
PKGDEST="$ROOT/out/arch"

log() { printf '\033[1;35m==>\033[0m %s\n' "$*"; }

# --------------------------------------------------------------- publish ---
# No build: hand the packages of the last build to repo/publish.sh (it signs, indexes and
# uploads them to the R2 repository).
if [ "${1:-}" = publish ]; then
    exec "$ROOT/repo/publish.sh"
fi

# --------------------------------------------------------------- release ---
# Publish the ISO of the last build for download (the Wired page): the ISO, SHA256SUMS signed
# with the repository's private key, the release notes from CHANGELOG.md and latest.json (what
# the page reads) go to $RELEASE_REMOTE/<version>/, served at $RELEASE_URL; then a git tag.
# A release is a commit: the tree must be clean and the ISO built after the last commit.
if [ "${1:-}" = release ]; then
    RELEASE_REMOTE=${RELEASE_REMOTE:-r2:wired-repo/iso}
    RELEASE_URL=${RELEASE_URL:-https://repo.lainiwakura.cc/iso}
    PRIVKEY=${PRIVKEY:-$HOME/wired/keys/privkey.pem}
    REL="$ROOT/out/release/$VERSION_ID"
    name=${ISO##*/}
    fail() { echo "release: $*" >&2; exit 1; }
    for tool in rclone openssl sha256sum git; do
        command -v "$tool" >/dev/null || fail "missing: $tool"
    done
    [ -f "$ISO" ] || fail "no out/$name: run ./build.sh first"
    [ -f "$PRIVKEY" ] || fail "no private key at $PRIVKEY (PRIVKEY=...)"
    [ -z "$(git status --porcelain)" ] || fail "uncommitted changes: commit them first (a release is a commit)"
    if git rev-parse -q --verify "refs/tags/v$VERSION_ID" >/dev/null; then
        fail "v$VERSION_ID is already released: bump VERSION_ID in overlay/etc/os-release"
    fi
    [ "$(stat -c %Y "$ISO")" -ge "$(git log -1 --format=%ct)" ] ||
        fail "out/$name is older than the last commit: run ./build.sh again"
    notes=$(awk -v v="$VERSION_ID" 'index($0, "## " v) == 1 { f = 1; next } f && /^## / { exit } f' CHANGELOG.md)
    [ -n "$(printf '%s' "$notes" | tr -d '[:space:]')" ] ||
        fail "CHANGELOG.md has no '## $VERSION_ID' section: write the release notes first"

    log "Preparing Wired Linux $VERSION_ID in out/release/$VERSION_ID"
    rm -rf "$REL"
    mkdir -p "$REL"
    cp "$ISO" "$REL/$name"
    (cd "$REL" && sha256sum "$name" > SHA256SUMS)
    # the repository's key: its public half is in repo/ and on the download server
    openssl dgst -sha256 -sign "$PRIVKEY" -out "$REL/SHA256SUMS.sig" "$REL/SHA256SUMS"
    openssl dgst -sha256 -verify repo/wired-repo.pub.pem -signature "$REL/SHA256SUMS.sig" "$REL/SHA256SUMS" \
        >/dev/null || fail "the signature doesn't verify with repo/wired-repo.pub.pem (another key?)"
    printf '# Wired Linux %s\n%s\n' "$VERSION" "$notes" > "$REL/CHANGELOG.md"
    kernel=$(ls "$PKGDEST"/linux-wired-*.pkg.tar.zst 2>/dev/null | sed -n 's|.*/linux-wired-\([^-]*\)-.*|\1|p' | head -n 1)
    sha=$(cut -d' ' -f1 "$REL/SHA256SUMS")
    cat > "$REL/latest.json" <<EOJ
{
  "version": "$VERSION_ID",
  "codename": "$CODENAME",
  "date": "$(date -u +%F)",
  "commit": "$(git rev-parse --short HEAD)",
  "kernel": "${kernel%_*}",
  "iso": "$RELEASE_URL/$VERSION_ID/$name",
  "size": $(stat -c %s "$ISO"),
  "sha256": "$sha",
  "sums": "$RELEASE_URL/$VERSION_ID/SHA256SUMS",
  "signature": "$RELEASE_URL/$VERSION_ID/SHA256SUMS.sig",
  "key": "$RELEASE_URL/wired.pub.pem",
  "changelog": "$RELEASE_URL/$VERSION_ID/CHANGELOG.md"
}
EOJ
    # --s3-no-check-bucket: the bucket exists, and R2 keys usually can't create buckets
    log "Uploading to $RELEASE_REMOTE/$VERSION_ID"
    rclone copy "$REL" "$RELEASE_REMOTE/$VERSION_ID" --progress --checksum --s3-no-check-bucket
    rclone copyto repo/wired-repo.pub.pem "$RELEASE_REMOTE/wired.pub.pem" --checksum --s3-no-check-bucket
    # last: the page only points at the new version once everything is there
    rclone copyto "$REL/latest.json" "$RELEASE_REMOTE/latest.json" --checksum --s3-no-check-bucket
    git tag -a "v$VERSION_ID" -m "Wired Linux $VERSION" -m "$notes"
    log "Released: $RELEASE_URL/$VERSION_ID/$name (sha256 $sha)"
    log "Tagged v$VERSION_ID (git push --tags if this tree has a remote)"
    cat <<EOV
Anyone can check a download with:
  curl -O $RELEASE_URL/$VERSION_ID/SHA256SUMS -O $RELEASE_URL/$VERSION_ID/SHA256SUMS.sig -O $RELEASE_URL/wired.pub.pem
  openssl dgst -sha256 -verify wired.pub.pem -signature SHA256SUMS.sig SHA256SUMS && sha256sum -c SHA256SUMS
EOV
    exit 0
fi

for tool in git make gcc flex bison bc xorriso grub-mkrescue busybox cpio fakeroot cargo loadkeys cmake pkg-config zstd depmod modinfo readelf realpath bsdtar pacman makepkg repo-add gpg; do
    command -v "$tool" >/dev/null || { echo "missing: $tool (see requirements at top of build.sh)"; exit 1; }
done
[ -d /usr/lib/grub/i386-pc ]     || { echo "missing: grub (BIOS modules)"; exit 1; }
[ -d /usr/lib/grub/x86_64-efi ]  || { echo "missing: grub (UEFI modules)"; exit 1; }
[ -d /usr/share/kbd/keymaps/i386 ] || { echo "missing: kbd (keyboard layouts)"; exit 1; }
[ -d /usr/share/zoneinfo/Europe ] || { echo "missing: tzdata (timezones)"; exit 1; }

LIMINE=11.4.1
E2FSPROGS=1.47.4
LINUX_FIRMWARE=${LINUX_FIRMWARE:-}
MIRROR=${MIRROR:-https://geo.mirror.pkgbuild.com}
CACHE="$ROOT/cache"
KEY=$(cut -d: -f1 "$ROOT/packages/wired-keyring/wired-trusted")
[ -n "$KEY" ] || { echo "no signing key in packages/wired-keyring/wired-trusted"; exit 1; }
gpg --list-secret-keys "$KEY" >/dev/null 2>&1 ||
    { echo "the secret key $KEY isn't in your keyring (see packages/wired-keyring)"; exit 1; }

# ----------------------------------------------------------------- tools ---
# Everything the live system needs to install itself. Cached in cache/.
mkdir -p "$CACHE"

log "Building wired-install and w"
for crate in installer w; do
    (cd "$crate" && RUSTFLAGS="-C target-feature=+crt-static" \
        cargo build --release --target x86_64-unknown-linux-gnu)
done
INSTALLER="$ROOT/installer/target/x86_64-unknown-linux-gnu/release/wired-install"
W_BIN="$ROOT/w/target/x86_64-unknown-linux-gnu/release/w"

if [ ! -x "$CACHE/limine-tool" ]; then
    log "Fetching Limine $LIMINE"
    rm -rf "$CACHE/limine"
    git clone --depth 1 --branch "v$LIMINE-binary" https://github.com/limine-bootloader/limine.git "$CACHE/limine"
    gcc -static -O2 -std=c99 -o "$CACHE/limine-tool" "$CACHE/limine/limine.c"
    strip "$CACHE/limine-tool"
fi

if [ ! -x "$CACHE/mke2fs" ]; then
    log "Building static mke2fs (e2fsprogs $E2FSPROGS)"
    rm -rf "$CACHE/e2fsprogs"
    git clone --depth 1 --branch "v$E2FSPROGS" https://github.com/tytso/e2fsprogs.git "$CACHE/e2fsprogs"
    mkdir -p "$CACHE/e2fsprogs/build"
    (cd "$CACHE/e2fsprogs/build" &&
        ../configure --disable-nls --disable-fuse2fs --disable-uuidd --disable-defrag \
            --disable-imager --disable-debugfs --disable-e2initrd-helper --without-libarchive \
            LDFLAGS=-static >/dev/null &&
        make -j"$(nproc)" libs >/dev/null && make -j"$(nproc)" -C misc mke2fs >/dev/null)
    cp "$CACHE/e2fsprogs/build/misc/mke2fs" "$CACHE/mke2fs"
    cp "$CACHE/e2fsprogs/build/misc/mke2fs.conf" "$CACHE/mke2fs.conf"
    strip "$CACHE/mke2fs"
fi

# Arch programs and their libraries for the live system, which is otherwise BusyBox only:
# Wi-Fi (wpa_supplicant, iw), disk encryption (cryptsetup), Btrfs (btrfs-progs), util-linux's
# disk tools (sfdisk, fdisk, cfdisk, lsblk, blkid...), pacman for the installer, and systemd's
# udev for libinput. The packages + dependencies are only downloaded (signatures checked
# against Arch's keyring) and unpacked here; the rootfs step copies the programs it needs and
# their libraries. Change the list and the next build fetches again.
LIVE_ARCH_PKGS="wpa_supplicant iw cryptsetup btrfs-progs util-linux ncurses libinput libxkbcommon xkeyboard-config fontconfig ttf-dejavu terminus-font libx11 gnupg pacman systemd"
LIVE_ARCH="$CACHE/live-arch"
if [ "$(cat "$LIVE_ARCH/.pkgs" 2>/dev/null)" != "$LIVE_ARCH_PKGS" ]; then
    log "Fetching Arch packages for the live system: $LIVE_ARCH_PKGS"
    rm -rf "$LIVE_ARCH"
    mkdir -p "$LIVE_ARCH/pkgs" "$LIVE_ARCH/db" "$LIVE_ARCH/files"
    {
        printf '[options]\nArchitecture = auto\nSigLevel = Required DatabaseOptional\n\n'
        for repo in core extra; do
            printf '[%s]\nServer = %s/$repo/os/$arch\n\n' "$repo" "${MIRROR%/}"
        done
    } > "$LIVE_ARCH/pacman.conf"
    fakeroot -- pacman -Sy --noconfirm --dbpath "$LIVE_ARCH/db" --cachedir "$LIVE_ARCH/pkgs" \
        --config "$LIVE_ARCH/pacman.conf"
    # shellcheck disable=SC2086
    fakeroot -- pacman -Sw --noconfirm --dbpath "$LIVE_ARCH/db" --cachedir "$LIVE_ARCH/pkgs" \
        --config "$LIVE_ARCH/pacman.conf" $LIVE_ARCH_PKGS
    for p in "$LIVE_ARCH"/pkgs/*.pkg.tar.zst; do
        bsdtar -xf "$p" -C "$LIVE_ARCH/files"
    done
    echo "$LIVE_ARCH_PKGS" > "$LIVE_ARCH/.pkgs"
fi

# The live system's pacman keyring: Arch's keys and Wired's, for the ISO's [wired] repo.
LIVE_GPG="$CACHE/live-gnupg"
if [ ! -f "$LIVE_GPG/.ready" ]; then
    log "Creating the live pacman keyring"
    rm -rf "$LIVE_GPG"
    fakeroot -- pacman-key --gpgdir "$LIVE_GPG" --init
    fakeroot -- pacman-key --gpgdir "$LIVE_GPG" --populate archlinux
    fakeroot -- gpg --homedir "$LIVE_GPG" --batch --import "$ROOT/packages/wired-keyring/wired.gpg"
    fakeroot -- pacman-key --gpgdir "$LIVE_GPG" --lsign-key "$KEY"
    touch "$LIVE_GPG/.ready"
fi

log "Building wired-install-gui"
GL="$CACHE/gui-link"
rm -rf "$GL"
mkdir -p "$GL/pkgconfig"
for so in libudev.so.1 libinput.so.10 libxkbcommon.so.0 libfontconfig.so.1 libfreetype.so.6; do
    ln -s "$LIVE_ARCH/files/usr/lib/$so" "$GL/${so%%.so*}.so"
done
for pc in libudev:udev:3.2.14 libinput:input:1.31.3 xkbcommon:xkbcommon:1.13.2 fontconfig:fontconfig:2.18.4 freetype2:freetype:26.4.20; do
    IFS=: read -r name lib ver <<< "$pc"
    printf 'libdir=%s\nincludedir=%s\nName: %s\nDescription: %s\nVersion: %s\nLibs: -L${libdir} -l%s\nCflags:\n' \
        "$GL" "$GL" "$name" "$name" "$ver" "$lib" > "$GL/pkgconfig/$name.pc"
done
(cd installer && PKG_CONFIG_LIBDIR="$GL/pkgconfig" PKG_CONFIG_PATH= LIBRARY_PATH="$GL" \
    RUSTFLAGS="-C link-arg=-Wl,--allow-shlib-undefined" \
    cargo build --release --features gui --bin wired-install-gui --target-dir target-gui)
GUI="$ROOT/installer/target-gui/release/wired-install-gui"

if [ ! -f "$CACHE/fw/LICENSE.amdgpu" ]; then
    # Only amdgpu/ is checked out (blobless sparse clone). The blobs are zstd-compressed
    # like distros ship them (CONFIG_FW_LOADER_COMPRESS_ZSTD): ~30 MB instead of ~90 MB
    # of RAM in the live system.
    log "Fetching AMD GPU firmware (linux-firmware ${LINUX_FIRMWARE:-latest})"
    # GitLab is upstream and supports partial clones; git.kernel.org ignores --filter and
    # streams the whole repo (which can die halfway), so it's only the fallback.
    LF="$CACHE/linux-firmware"
    rm -rf "$CACHE/fw"
    fetched=
    # a checkout from an earlier, interrupted run is reused
    [ -n "$(ls -A "$LF/amdgpu" 2>/dev/null)" ] && fetched=1
    [ -n "$fetched" ] || for url in https://gitlab.com/kernel-firmware/linux-firmware.git \
               https://git.kernel.org/pub/scm/linux/kernel/git/firmware/linux-firmware.git; do
        for try in 1 2; do
            rm -rf "$LF"
            if git clone --depth 1 ${LINUX_FIRMWARE:+--branch "$LINUX_FIRMWARE"} --filter=blob:none \
                    --sparse "$url" "$LF" && git -C "$LF" sparse-checkout set amdgpu; then
                fetched=1
                break 2
            fi
            log "linux-firmware: attempt $try from ${url#https://} failed"
        done
    done
    [ -n "$fetched" ] || { echo "couldn't download linux-firmware (amdgpu/); check your connection and rerun"; exit 1; }
    mkdir -p "$CACHE/fw/amdgpu"
    find "$LF/amdgpu" -maxdepth 1 -type f -print0 |
        xargs -0 zstd -q --check --output-dir-flat "$CACHE/fw/amdgpu"
    # WHENCE "Link:" lines are symlinks made at install time. Wired copies them instead:
    # wired-install picks the blobs a GPU used by their atime, and through a symlink only
    # the target's atime changes, so the name the kernel asked for would be missed.
    sed -n 's|^Link: amdgpu/\([^ ]*\) -> \(.*\)$|\1 \2|p' "$LF/WHENCE" | while read -r name target; do
        src=$(cd "$LF/amdgpu" && realpath -m "$target")
        case "$src" in "$LF/amdgpu/"*) ;; *) continue ;; esac
        if [ -f "$CACHE/fw/amdgpu/${src##*/}.zst" ]; then
            cp "$CACHE/fw/amdgpu/${src##*/}.zst" "$CACHE/fw/amdgpu/$name.zst"
        fi
    done
    # newer linux-firmware keeps the licenses in LICENSES/ (outside the sparse checkout)
    git -C "$LF" show HEAD:LICENSES/LICENSE.amdgpu > "$CACHE/fw/LICENSE.amdgpu.tmp" 2>/dev/null ||
        git -C "$LF" show HEAD:LICENSE.amdgpu > "$CACHE/fw/LICENSE.amdgpu.tmp"
    mv "$CACHE/fw/LICENSE.amdgpu.tmp" "$CACHE/fw/LICENSE.amdgpu"
fi

if [ ! -d "$CACHE/keymaps" ]; then
    log "Compiling keyboard layouts"
    mkdir -p "$CACHE/keymaps"
    for spec in us:qwerty/us us-intl:qwerty/us-acentos br-abnt2:qwerty/br-abnt2 \
                br-latin1:qwerty/br-latin1-us uk:qwerty/uk pt-latin1:qwerty/pt-latin1 es:qwerty/es \
                la-latin1:qwerty/la-latin1 it:qwerty/it de:qwertz/de-latin1 \
                de-nodeadkeys:qwertz/de-latin1-nodeadkeys fr:azerty/fr-latin9 dvorak:dvorak/dvorak; do
        src="/usr/share/kbd/keymaps/i386/${spec#*:}.map.gz"
        if [ -f "$src" ]; then
            loadkeys -b -q "$src" > "$CACHE/keymaps/${spec%%:*}.bmap"
        else
            echo "keymap: $src not found, skipping ${spec%%:*}"
        fi
    done
fi

rm -rf "$WORK"

# -------------------------------------------------------------- packages ---
log "Building the Wired packages"
mkdir -p "$PKGDEST" "$ROOT/out"
KV=$(sed -n 's/^pkgver=//p' packages/linux-wired/PKGBUILD)
KERNEL_REV=${KERNEL_REV:-$(sed -n "s/^$KV=//p" kernel/revisions 2>/dev/null | tail -n 1)}
BASE_REV=${BASE_REV:-$(sed -n "s/^$VERSION_ID=//p" packages/wired-base/revisions 2>/dev/null | tail -n 1)}
export KERNEL_REV BASE_REV PKGDEST SRCDEST="$CACHE"
# out/arch keeps older builds for repo/publish.sh: the ISO only takes this build's files
BUILT=()
for p in linux-wired wired-base wired-keyring psyche; do
    ( cd "packages/$p" && PACKAGER="Wired Linux <repo@lainiwakura.cc>" makepkg -f --nodeps --noconfirm )
    mapfile -t -O "${#BUILT[@]}" BUILT < <(cd "packages/$p" && makepkg --packagelist | grep -v -- -debug-)
done
for f in "${BUILT[@]}"; do
    [ -f "$f" ] || { echo "makepkg didn't make $f"; exit 1; }
    [ -f "$f.sig" ] || gpg --batch --yes --default-key "$KEY" --detach-sign "$f"
done
KPKG=$(printf '%s\n' "${BUILT[@]}" | grep '/linux-wired-[^/]*$')
rm -rf "$WORK/kernel-pkg"
mkdir -p "$WORK/kernel-pkg"
bsdtar -xf "$KPKG" -C "$WORK/kernel-pkg"
KVER=$(ls "$WORK/kernel-pkg/usr/lib/modules" | head -n 1)
VMLINUZ="$WORK/kernel-pkg/usr/lib/modules/$KVER/vmlinuz"
log "Kernel $KVER"

mkdir -p "$WORK/rootfs" "$WORK/iso/boot/grub" "$ROOT/out"

# ---------------------------------------------------------------- rootfs ---
R="$WORK/rootfs"
log "Building root filesystem"
mkdir -p "$R"/{bin,sbin,usr/bin,usr/sbin,etc,proc,sys,dev,tmp,run,root,var/log,mnt}
chmod 1777 "$R/tmp"
ln -sfn usr/lib "$R/lib"
cp -a overlay/. "$R/"
# what pacman reads for its CheckSpace (and util-linux for mount points): the kernel's own list
ln -sfn ../proc/self/mounts "$R/etc/mtab"
sed -i -e "s/^PRETTY_NAME=.*/PRETTY_NAME=\"$PRETTY_NAME\"/" -e "s/^VERSION=.*/VERSION=\"$VERSION\"/" "$R/etc/os-release"
# scripts must stay executable even if a copy of the repo lost the bits (init can't run rcS)
chmod 755 "$R/etc/init.d/rcS" "$R/etc/init.d/rcK"
for f in overlay/usr/bin/*; do chmod 755 "$R/usr/bin/${f##*/}"; done
install -Dm755 packages/wired-base/wired-palette "$R/usr/bin/wired-palette"
install -Dm644 packages/wired-base/palette      "$R/usr/share/wired/palette"
printf ' WIRED LINUX %s %s\n \\n  \xc2\xb7  \\l  \xc2\xb7  kernel \\r\n\n' "$VERSION_ID" "$(printf '%s' "$CODENAME" | tr '[:lower:]' '[:upper:]')" > "$R/etc/issue"

cp "$(command -v busybox)" "$R/bin/busybox"
for applet in $("$R/bin/busybox" --list-full); do
    [ -e "$R/$applet" ] && continue
    case "$applet" in
        bin/*)      ln -s busybox             "$R/$applet" ;;
        sbin/*)     ln -s ../bin/busybox      "$R/$applet" ;;
        usr/bin/*|usr/sbin/*) ln -s ../../bin/busybox "$R/$applet" ;;
    esac
done
ln -sf bin/busybox "$R/init"     # kernel runs /init -> busybox acts as init

# installer + what it needs
install -Dm755 "$INSTALLER"             "$R/usr/bin/wired-install"
install -Dm755 "$CACHE/limine-tool"     "$R/usr/sbin/limine"
install -Dm755 "$CACHE/mke2fs"          "$R/usr/sbin/mke2fs"
ln -sf mke2fs                           "$R/usr/sbin/mkfs.ext4"
install -Dm644 "$CACHE/mke2fs.conf"     "$R/etc/mke2fs.conf"
install -Dm755 "$W_BIN"                 "$R/usr/bin/w"
# CA bundle for HTTPS mirrors (Arch's generated Mozilla bundle)
mkdir -p "$R/etc/ssl/certs"
cp -L /etc/ssl/certs/ca-certificates.crt "$R/etc/ssl/certs/ca-certificates.crt"
# Wired's packages for wired-install (a local, signed repository: kernel + tools)
install -d "$R/usr/lib/wired/repo"
for f in "${BUILT[@]}"; do cp "$f" "$f.sig" "$R/usr/lib/wired/repo/"; done
( cd "$R/usr/lib/wired/repo" && repo-add -s -k "$KEY" wired.db.tar.gz ./*.pkg.tar.zst >/dev/null )
# the kernel package: modules for udev and the installer's dracut, vmlinuz on the ISO
bsdtar -xf "$KPKG" -C "$R"
# the live keyring (Arch + Wired) and pacman.conf: Arch mirrors, then the ISO's [wired] repo
mkdir -p "$R/etc/pacman.d" "$R/var/lib/pacman" "$R/var/cache/pacman/pkg"
cp -a "$LIVE_GPG" "$R/etc/pacman.d/gnupg"
rm -f "$R/etc/pacman.d/gnupg/.ready"
{
    printf '[options]\nArchitecture = auto\nSigLevel = Required DatabaseOptional\nLocalFileSigLevel = Optional\n'
    # wired-strap installs with this file: microcode goes in the initramfs, not on the ESP
    printf 'NoExtract = boot/amd-ucode.img boot/intel-ucode.img\n\n'
    for repo in core extra; do
        printf '[%s]\nServer = %s/$repo/os/$arch\n\n' "$repo" "${MIRROR%/}"
    done
    printf '[wired]\nServer = file:///usr/lib/wired/repo\n'
} > "$R/etc/pacman.conf"
mkdir -p "$R/var/lib/pacman/sync"
cp -L "$R/usr/lib/wired/repo/wired.db" "$R/var/lib/pacman/sync/wired.db"
# GPU firmware: the built-in amdgpu driver reads it from here at boot (the initramfs
# is unpacked before drivers probe); wired-install copies what the GPU used
mkdir -p "$R/usr/lib/firmware"
cp -r "$CACHE/fw/amdgpu" "$R/usr/lib/firmware/"
install -m644 "$CACHE/fw/LICENSE.amdgpu" "$R/usr/lib/firmware/LICENSE.amdgpu"

# Arch programs (fetched above) + the libraries they need, found through their ELF NEEDED
# entries. They replace BusyBox's applets of the same name; glibc's loader is reached through
# /lib64 like on any x86_64 system.
LA="$LIVE_ARCH/files"
mkdir -p "$R/usr/lib"
ln -sfn usr/lib "$R/lib64"
ln -sfn lib "$R/usr/lib64"
live_deps() {
    local so d found
    for so in $(readelf -d "$1" | sed -n 's/.*(NEEDED).*\[\(.*\)\]$/\1/p'); do
        found=
        for d in usr/lib usr/lib/systemd; do
            if [ -e "$R/$d/$so" ]; then found=1; break; fi
            [ -e "$LA/$d/$so" ] || continue
            mkdir -p "$R/$d"
            cp -L "$LA/$d/$so" "$R/$d/$so"
            live_deps "$R/$d/$so"
            found=1
            break
        done
        [ -n "$found" ] || { echo "live system: $so (needed by ${1##*/}) isn't in the Arch packages"; exit 1; }
    done
}
install -Dm755 "$LA/usr/bin/pacman" "$R/usr/bin/pacman"
live_deps "$R/usr/bin/pacman"
for prog in wpa_supplicant wpa_cli wpa_passphrase iw cryptsetup mkfs.btrfs btrfs \
            sfdisk fdisk cfdisk lsblk blkid wipefs findmnt gpg; do
    src=
    for d in usr/bin usr/sbin; do
        if [ -f "$LA/$d/$prog" ]; then src="$LA/$d/$prog"; break; fi
    done
    [ -n "$src" ] || { echo "live system: $prog isn't in the Arch packages ($LIVE_ARCH_PKGS)"; exit 1; }
    for d in bin sbin usr/bin usr/sbin; do rm -f "$R/$d/$prog"; done    # BusyBox's applet
    install -m755 "$src" "$R/usr/bin/$prog"
    live_deps "$R/usr/bin/$prog"
done
install -Dm755 "$GUI" "$R/usr/bin/wired-install-gui"
strip "$R/usr/bin/wired-install-gui"
live_deps "$R/usr/bin/wired-install-gui"
for so in libudev.so.1 libinput.so.10 libxkbcommon.so.0; do
    cp -L "$LA/usr/lib/$so" "$R/usr/lib/$so"
    live_deps "$R/usr/lib/$so"
done
install -Dm755 "$LA/usr/lib/systemd/systemd-udevd" "$R/usr/lib/systemd/systemd-udevd"
live_deps "$R/usr/lib/systemd/systemd-udevd"
install -Dm755 "$LA/usr/bin/udevadm" "$R/usr/bin/udevadm"
live_deps "$R/usr/bin/udevadm"
mkdir -p "$R/usr/lib/udev" "$R/etc/udev"
cp -a "$LA/usr/lib/udev/." "$R/usr/lib/udev/"
rm -rf "$R/usr/lib/udev/hwdb.d" "$R"/usr/lib/udev/libinput-fuzz-*
cp -a "$LA/etc/udev/." "$R/etc/udev/" 2>/dev/null || true
for f in "$R"/usr/lib/udev/*; do
    if [ -f "$f" ] && [ -x "$f" ]; then live_deps "$f"; fi
done
OVERPASS="$CACHE/overpass-3.0.5.zip"
if [ ! -f "$OVERPASS" ]; then
    curl -fsSL -o "$OVERPASS.part" https://github.com/RedHatOfficial/Overpass/releases/download/v3.0.5/overpass-3.0.5.zip
    mv "$OVERPASS.part" "$OVERPASS"
fi
echo "87d738d647546f95996f8a2ad9e2d4b19f93718e7a1695a3831d2d900d132562  $OVERPASS" | sha256sum -c --quiet
mkdir -p "$R/usr/share/X11" "$R/usr/share/fonts/overpass" "$R/usr/share/fonts/dejavu"
unzip -joq "$OVERPASS" -d "$R/usr/share/fonts/overpass" \
    Overpass-3.0.5/webfonts/overpass-webfont/overpass-regular.ttf \
    Overpass-3.0.5/webfonts/overpass-webfont/overpass-semibold.ttf \
    Overpass-3.0.5/webfonts/overpass-mono-webfont/overpass-mono-regular.ttf \
    Overpass-3.0.5/webfonts/overpass-mono-webfont/overpass-mono-semibold.ttf \
    Overpass-3.0.5/LICENSE.md
# Arch keeps the layouts in xkeyboard-config-2, and X11/xkb is a link to it: copy both, or the
# graphical installer has no keymap and dies at the first key press
cp -a "$LA/usr/share/xkeyboard-config-2" "$R/usr/share/"
cp -a "$LA/usr/share/X11/xkb" "$R/usr/share/X11/"
[ -f "$R/usr/share/X11/xkb/rules/evdev" ] || { echo "xkb data missing from the live system"; exit 1; }
mkdir -p "$R/usr/share/X11/locale/en_US.UTF-8"
for f in compose.dir locale.alias locale.dir en_US.UTF-8/Compose; do
    install -m644 "$LA/usr/share/X11/locale/$f" "$R/usr/share/X11/locale/$f"
done
cp -a "$LA/usr/share/libinput" "$R/usr/share/"
cp -a "$LA/etc/fonts" "$R/etc/"
cp -a "$LA/usr/share/fontconfig" "$R/usr/share/"
f=$(find "$LA/usr/share/fonts" -name DejaVuSansMono.ttf | head -n 1)
if [ -n "$f" ]; then install -m644 "$f" "$R/usr/share/fonts/dejavu/"; fi
mkdir -p "$R/usr/share/wired"
gzip -dc "$LA/usr/share/kbd/consolefonts/ter-v16n.psf.gz" > "$R/usr/share/wired/ter-v16n.psf"
install -m644 packages/wired-base/terminus-OFL.txt "$R/usr/share/wired/terminus-OFL.txt"
# glibc's loader (libc.so.6 names it as NEEDED, so it's in /usr/lib already)
[ -e "$R/usr/lib/ld-linux-x86-64.so.2" ] || cp -L "$LA/usr/lib/ld-linux-x86-64.so.2" "$R/usr/lib/"
# terminal descriptions for cfdisk (ncurses)
for t in l/linux v/vt100 v/vt102 v/vt220 x/xterm x/xterm-256color s/screen s/screen-256color; do
    if [ -f "$LA/usr/share/terminfo/$t" ]; then install -Dm644 "$LA/usr/share/terminfo/$t" "$R/usr/share/terminfo/$t"; fi
done
mkdir -p "$R/etc/wpa_supplicant" "$R/run"

# Wi-Fi firmware: what the kernel's wireless drivers declare (modinfo), taken from linux-firmware
# with WHENCE's links resolved (the file is copied under the name the driver asks for). When a
# declared iwlwifi API isn't in linux-firmware, the newest older one is taken (the driver falls
# back to it). zstd-compressed and cached in cache/fw-wifi.
LF="$CACHE/linux-firmware"
WIFI_DIRS="intel/iwlwifi ath10k ath11k ath12k rtw88 rtw89 rtlwifi brcm mediatek LICENSES"
want="$WIFI_DIRS $(git -C "$LF" rev-parse HEAD)"
if [ "$(cat "$CACHE/fw-wifi/.dirs" 2>/dev/null)" != "$want" ]; then
    log "Fetching Wi-Fi firmware from linux-firmware ($WIFI_DIRS)"
    git -C "$LF" sparse-checkout add $WIFI_DIRS ||
        { echo "couldn't download the Wi-Fi firmware; check your connection and rerun"; exit 1; }
    rm -rf "$CACHE/fw-wifi"
    mkdir -p "$CACHE/fw-wifi"
    echo "$want" > "$CACHE/fw-wifi/.dirs"
fi
(cd "$LF" && find . -path ./.git -prune -o -type f -print | sed 's|^\./||' | awk '{print $0, $0}') > "$WORK/fw-map"
sed -n 's/^Link: \([^ ]*\) -> \(.*\)$/\1 \2/p' "$LF/WHENCE" | while read -r name target; do
    src=$(realpath -m --relative-to="$LF" "$LF/$(dirname "$name")/$target")
    if [ -f "$LF/$src" ]; then echo "$name $src"; fi
done >> "$WORK/fw-map"
find "$R/lib/modules/$KVER/kernel/drivers/net/wireless" -name '*.ko*' -exec modinfo -F firmware {} \; |
    sort -u > "$WORK/fw-declared"
awk '
    NR == FNR { if (!($1 in src)) { src[$1] = $2; names[++n] = $1 }; next }
    {
        p = $0
        if (p ~ /[*?]/) {                       # a glob, e.g. ath11k/WCN6855/hw2.0/*
            re = p; gsub(/[.+]/, "\\\\&", re); gsub(/\*/, "[^/]*", re); gsub(/\?/, "[^/]", re)
            for (i = 1; i <= n; i++) if (names[i] ~ ("^" re "$")) print names[i], src[names[i]]
        } else if (p in src) {
            print p, src[p]
        } else if (match(p, /-[0-9]+\.ucode$/)) {   # iwlwifi: newest older API
            base = substr(p, 1, RSTART); api = substr(p, RSTART + 1) + 0; best = -1
            for (i = 1; i <= n; i++) {
                nm = names[i]
                if (substr(nm, 1, length(base)) != base) continue
                v = substr(nm, length(base) + 1)
                if (v !~ /^[0-9]+\.ucode$/) continue
                v += 0
                if (v <= api && v > best) { best = v; pick = nm }
            }
            if (best >= 0) print pick, src[pick]
        }
    }' "$WORK/fw-map" "$WORK/fw-declared" | sort -u > "$WORK/fw-wifi"
while read -r name src; do
    c="$CACHE/fw-wifi/$src.zst"
    if [ ! -f "$c" ]; then
        mkdir -p "${c%/*}"
        zstd -q --check -o "$c" "$LF/$src"
    fi
    install -Dm644 "$c" "$R/lib/firmware/$name.zst"
done < "$WORK/fw-wifi"
cp -r "$LF/LICENSES" "$R/lib/firmware/"
install -m644 "$LF/WHENCE" "$R/lib/firmware/WHENCE"
log "Wi-Fi firmware: $(wc -l < "$WORK/fw-wifi") files, $(du -sh "$R/lib/firmware" | cut -f1) of firmware in the live system"
install -Dm644 "$CACHE/limine/BOOTX64.EFI"     "$R/usr/lib/wired/limine/BOOTX64.EFI"
install -Dm644 "$CACHE/limine/limine-bios.sys" "$R/usr/lib/wired/limine/limine-bios.sys"
mkdir -p "$R/usr/share/keymaps" "$R/usr/share/zoneinfo"
cp "$CACHE"/keymaps/*.bmap "$R/usr/share/keymaps/"
for z in Africa America Antarctica Asia Atlantic Australia Europe Indian Pacific Etc UTC; do
    cp -rL "/usr/share/zoneinfo/$z" "$R/usr/share/zoneinfo/"
done

# ------------------------------------------------------------- initramfs ---
log "Packing initramfs"
fakeroot -- sh -c "
    mknod -m 600 '$R/dev/console' c 5 1
    mknod -m 666 '$R/dev/null'    c 1 3
    cd '$R' && find . | cpio -o -H newc --quiet
" | gzip -9 > "$WORK/iso/boot/initrd.gz"
cp "$VMLINUZ" "$WORK/iso/boot/vmlinuz"

# ------------------------------------------------------------------ GRUB ---
mkdir -p "$WORK/iso/boot/grub/themes/wired"
cp design/grub/* "$WORK/iso/boot/grub/themes/wired/"
cat > "$WORK/iso/boot/grub/grub.cfg" <<EOF
set timeout=5
set default=0
set color_normal=light-gray/black
set menu_color_normal=light-gray/black
set menu_color_highlight=white/red

insmod all_video
insmod gfxterm
insmod png
loadfont unicode
set gfxmode=auto
terminal_output gfxterm
set theme=/boot/grub/themes/wired/theme.txt

menuentry "wired    $(printf '%-18s' "$VERSION_ID") live" {
    linux  /boot/vmlinuz console=ttyS0,115200 console=tty0 quiet loglevel=3
    initrd /boot/initrd.gz
}
menuentry "wired    $(printf '%-18s' "$VERSION_ID") text" {
    linux  /boot/vmlinuz console=ttyS0,115200 console=tty0 quiet loglevel=3 wired.text
    initrd /boot/initrd.gz
}
menuentry "wired    $(printf '%-18s' "$VERSION_ID") verbose" {
    linux  /boot/vmlinuz console=ttyS0,115200 console=tty0
    initrd /boot/initrd.gz
}
menuentry "wired    $(printf '%-18s' "$VERSION_ID") rescue" {
    linux  /boot/vmlinuz console=ttyS0,115200 console=tty0 nomodeset
    initrd /boot/initrd.gz
}
if [ "\$grub_platform" = "efi" ]; then
    menuentry "firmware settings" { fwsetup }
fi
menuentry "reboot"    { reboot }
menuentry "power off" { halt }
EOF

log "Creating ISO"
grub-mkrescue -o "$ISO" "$WORK/iso" -- -volid WIRED_LINUX 2>/dev/null

log "Done: $ISO ($(du -h "$ISO" | cut -f1), kernel $KVER)"
log "Packages to publish: $PKGDEST"

if [ "${1:-}" = run ]; then
    exec qemu-system-x86_64 -m 1G -cdrom "$ISO" -nic user,model=e1000 \
        -device qemu-xhci -device usb-tablet \
        ${KVM:+-enable-kvm} -serial mon:stdio
fi
