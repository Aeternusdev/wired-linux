#!/usr/bin/env bash
# Wired Linux — build a bootable live ISO (BIOS + UEFI)
#
#   kernel  : Linux stable (Greg Kroah-Hartman's tree, the newest 7.3.y by default), compiled
#             from source (x86_64_defconfig + kernel/wired.config; boot essentials built
#             in, GPU and HID input as modules), packaged as linux-wired
#   packages: linux-wired + wired-base (w, fetch, wired-kernel) -> out/repo/x86_64/,
#             also shipped in the ISO for wired-install
#   firmware: amdgpu blobs from linux-firmware, zstd-compressed, for the live system
#   userland: BusyBox (static)
#   init    : BusyBox init + overlay/etc/init.d/rcS
#   boot    : GRUB via grub-mkrescue (hybrid ISO: works as CD or USB stick)
#   install : wired-install (Rust TUI, installer/) -> GPT + ext4 + Limine,
#             Void Linux base system via a static xbps, w (pacman-style xbps)
#
# Requirements (Ubuntu/Zorin/Debian):
#   sudo apt install build-essential flex bison bc libelf-dev libssl-dev git \
#                    xorriso grub-pc-bin grub-efi-amd64-bin grub-common mtools \
#                    busybox-static cpio fakeroot kbd console-data tzdata \
#                    cmake pkg-config zlib1g-dev libbz2-dev liblzma-dev libzstd-dev \
#                    ca-certificates zstd
#   + Rust (https://rustup.rs)
#
# Usage: ./build.sh          -> out/wired-linux-<version>.iso
#        ./build.sh run      -> build, then boot it in QEMU
#        KERNEL=7.4 ./build.sh      (a series: its newest stable release; or exact: 7.3.5)
#        KERNEL_REV=2 ./build.sh    (one-off linux-wired revision; the usual place for it is
#                                    kernel/revisions: bump it when only the config changed)
#        LINUX_FIRMWARE=20261110 ./build.sh   (a linux-firmware tag; default: latest)
#        ./build.sh publish  -> copy the built packages to $REPO_DIR/x86_64 (~/wired/repo) and
#                               run $PUBLISH_SCRIPT (~/wired/publish-repo.sh): sign + upload
set -euo pipefail

cd "$(dirname "$(readlink -f "$0")")"
ROOT=$PWD
. overlay/etc/os-release
KERNEL=${KERNEL:-7.3}
STABLE=https://github.com/gregkh/linux.git
ISO="$ROOT/out/wired-linux-${VERSION_ID}.iso"
WORK="$ROOT/work"
PKGS="$ROOT/out/repo/x86_64"

log() { printf '\033[1;35m==>\033[0m %s\n' "$*"; }

# --------------------------------------------------------------- publish ---
# No build: hand the packages of the last build to the publish script (which re-indexes,
# signs with your private key and uploads). The static xbps tools go first in PATH.
if [ "${1:-}" = publish ]; then
    REPO_DIR=${REPO_DIR:-$HOME/wired/repo}
    PUBLISH_SCRIPT=${PUBLISH_SCRIPT:-$HOME/wired/publish-repo.sh}
    ls "$PKGS"/*.xbps >/dev/null 2>&1 || { echo "no packages in $PKGS: run ./build.sh first"; exit 1; }
    [ -f "$PUBLISH_SCRIPT" ] || { echo "publish script not found: $PUBLISH_SCRIPT"; exit 1; }
    mkdir -p "$REPO_DIR/x86_64"
    # A published package never changes under the same version: a rebuild produces another
    # archive (other hash), and replacing it would break clients' checks. Bump the version or
    # the revision (kernel/revisions) to publish a rebuild.
    for f in "$PKGS"/*.xbps; do
        dest="$REPO_DIR/x86_64/${f##*/}"
        if [ -f "$dest" ]; then
            if ! cmp -s "$f" "$dest"; then
                log "${f##*/}: already published (a different build); keeping the published one"
            fi
            continue
        fi
        log "${f##*/} -> $REPO_DIR/x86_64/"
        cp "$f" "$REPO_DIR/x86_64/"
    done
    PATH="$ROOT/cache/xbps-static:$PATH" REPO_DIR="$REPO_DIR" exec sh "$PUBLISH_SCRIPT"
fi

for tool in git make gcc flex bison bc xorriso grub-mkrescue busybox cpio fakeroot cargo loadkeys cmake pkg-config zstd depmod; do
    command -v "$tool" >/dev/null || { echo "missing: $tool (see requirements at top of build.sh)"; exit 1; }
done
[ -d /usr/lib/grub/i386-pc ]     || { echo "missing: grub-pc-bin (BIOS boot)"; exit 1; }
[ -d /usr/lib/grub/x86_64-efi ]  || { echo "missing: grub-efi-amd64-bin (UEFI boot)"; exit 1; }
[ -d /usr/share/keymaps/i386 ]   || { echo "missing: console-data (keyboard layouts)"; exit 1; }
[ -d /usr/share/zoneinfo/Europe ] || { echo "missing: tzdata (timezones)"; exit 1; }

LIMINE=11.4.1
E2FSPROGS=1.47.4
XBPS=0.60.7
LIBARCHIVE=3.8.11
LINUX_FIRMWARE=${LINUX_FIRMWARE:-}
CACHE="$ROOT/cache"

# ---------------------------------------------------------------- kernel ---
# KERNEL is a series (7.3 -> its newest stable release) or an exact version (7.3.5)
case "$KERNEL" in
    *.*.*) KVERSION=$KERNEL ;;
    *)  KVERSION=$(git ls-remote --tags "$STABLE" "refs/tags/v$KERNEL.*" 2>/dev/null |
            sed -n 's|.*refs/tags/v\([0-9][0-9.]*\)$|\1|p' | sort -V | tail -n 1 || true)
        KVERSION=${KVERSION:-$KERNEL} ;;   # no point release yet (or offline): the .0
esac
SERIES=$(echo "$KVERSION" | cut -d. -f1,2)
KSRC="$ROOT/kernel-src/linux-$SERIES"     # one tree per series: point releases build incrementally
want=$KVERSION; case "$want" in *.*.*) ;; *) want=$want.0 ;; esac

if [ ! -d "$KSRC/.git" ]; then
    log "Fetching Linux v$KVERSION (stable tree)"
    mkdir -p "$ROOT/kernel-src"
    git clone --depth 1 --branch "v$KVERSION" "$STABLE" "$KSRC"
elif [ "$(make -C "$KSRC" -s kernelversion)" != "$want" ]; then
    log "Updating the kernel source to v$KVERSION"
    git -C "$KSRC" fetch --depth 1 "$STABLE" "refs/tags/v$KVERSION:refs/tags/v$KVERSION"
    git -C "$KSRC" checkout -q "v$KVERSION"
fi
KERNEL=$KVERSION

log "Configuring Linux v$KERNEL"
make -C "$KSRC" -s x86_64_defconfig
"$KSRC/scripts/kconfig/merge_config.sh" -m -O "$KSRC" "$KSRC/.config" kernel/wired.config >/dev/null
make -C "$KSRC" -s olddefconfig

log "Compiling Linux v$KERNEL (first build takes a while; later builds are incremental)"
make -C "$KSRC" -j"$(nproc)" bzImage modules
KVER=$(make -C "$KSRC" -s kernelrelease)

# ----------------------------------------------------------------- tools ---
# Everything the live system needs to install itself. All static binaries,
# because the live system has no libc. Cached in cache/.
mkdir -p "$CACHE"

log "Building wired-install and w"
for crate in installer w; do
    (cd "$crate" && RUSTFLAGS="-C target-feature=+crt-static" \
        cargo build --release --target x86_64-unknown-linux-gnu)
done
INSTALLER="$ROOT/installer/target/x86_64-unknown-linux-gnu/release/wired-install"
W_BIN="$ROOT/w/target/x86_64-unknown-linux-gnu/release/w"

if [ ! -x "$CACHE/xbps-static/xbps-install" ]; then
    # static xbps: a minimal libarchive (zstd/xz/zlib/bzip2 only) keeps the link simple
    log "Building static xbps $XBPS (libarchive $LIBARCHIVE)"
    rm -rf "$CACHE/libarchive" "$CACHE/la-build" "$CACHE/la-prefix" "$CACHE/xbps" "$CACHE/xbps-static"
    git clone --depth 1 --branch "v$LIBARCHIVE" https://github.com/libarchive/libarchive.git "$CACHE/libarchive"
    cmake -S "$CACHE/libarchive" -B "$CACHE/la-build" -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_INSTALL_PREFIX="$CACHE/la-prefix" -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
        -DBUILD_SHARED_LIBS=OFF -DENABLE_TEST=OFF -DENABLE_TAR=OFF -DENABLE_CPIO=OFF \
        -DENABLE_CAT=OFF -DENABLE_UNZIP=OFF -DENABLE_LIBXML2=OFF -DENABLE_EXPAT=OFF \
        -DENABLE_ACL=OFF -DENABLE_ICONV=OFF -DENABLE_NETTLE=OFF -DENABLE_OPENSSL=OFF \
        -DENABLE_LZ4=OFF -DENABLE_LIBB2=OFF -DENABLE_LZO=OFF -DENABLE_PCREPOSIX=OFF \
        -DENABLE_PCRE2POSIX=OFF -DENABLE_MBEDTLS=OFF \
        -DENABLE_ZSTD=ON -DENABLE_LZMA=ON -DENABLE_ZLIB=ON -DENABLE_BZip2=ON >/dev/null
    cmake --build "$CACHE/la-build" -j"$(nproc)" >/dev/null
    cmake --install "$CACHE/la-build" >/dev/null
    git clone --depth 1 --branch "$XBPS" https://github.com/void-linux/xbps.git "$CACHE/xbps"
    (
        cd "$CACHE/xbps"
        export PKG_CONFIG_PATH="$CACHE/la-prefix/lib/pkgconfig"
        PKG_CONFIG="pkg-config --static" ./configure --prefix=/usr --sysconfdir=/etc --enable-static >/dev/null
        echo "LIBXBPS_LDFLAGS += -L$CACHE/la-prefix/lib -larchive -lzstd -llzma -lbz2 -lz -lm" >> config.mk
        echo "LDFLAGS += -lzstd -llzma -lbz2 -lz -lm" >> config.mk
        make -j"$(nproc)" >/dev/null
    )
    mkdir -p "$CACHE/xbps-static"
    for f in "$CACHE"/xbps/bin/*/*.static; do
        install -m755 "$f" "$CACHE/xbps-static/$(basename "$f" .static)"
        strip "$CACHE/xbps-static/$(basename "$f" .static)"
    done
fi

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

if [ ! -d "$CACHE/void-keys" ]; then
    log "Fetching Void Linux repository signing keys"
    rm -rf "$CACHE/void-packages"
    git clone --depth 1 --filter=blob:none --sparse https://github.com/void-linux/void-packages.git "$CACHE/void-packages"
    git -C "$CACHE/void-packages" sparse-checkout set common/repo-keys
    mkdir -p "$CACHE/void-keys"
    cp "$CACHE"/void-packages/common/repo-keys/*.plist "$CACHE/void-keys/"
fi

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
    for spec in us:qwerty/us us-intl:qwerty/us-intl.iso15 br-abnt2:qwerty/br-abnt2 \
                br-latin1:qwerty/br-latin1 uk:qwerty/uk pt-latin1:qwerty/pt-latin1 es:qwerty/es \
                la-latin1:qwerty/la-latin1 it:qwerty/it de:qwertz/de-latin1 \
                de-nodeadkeys:qwertz/de-latin1-nodeadkeys fr:azerty/fr-latin9 dvorak:dvorak/dvorak; do
        loadkeys -b -q "/usr/share/keymaps/i386/${spec#*:}.kmap.gz" > "$CACHE/keymaps/${spec%%:*}.bmap"
    done
fi

rm -rf "$WORK"

# Wired's own repository: its public key in xbps' format (the file name is the key's MD5
# fingerprint, computed like xbps does: over the ssh-rsa encoding) + its URL, for the ISO
# (wired-install) and for wired-base (so key or URL changes reach installed systems)
if [ -f repo/wired-repo.pub.pem ]; then
    for tool in openssl ssh-keygen base64; do
        command -v "$tool" >/dev/null || { echo "missing: $tool (needed for repo/wired-repo.pub.pem)"; exit 1; }
    done
    ( . repo/wired.conf
      [ -n "${URL:-}" ] || { echo "repo/wired.conf: URL is empty"; exit 1; }
      fp=$(ssh-keygen -i -m PKCS8 -f repo/wired-repo.pub.pem | ssh-keygen -l -E md5 -f - | awk '{print $2}')
      fp=${fp#MD5:}
      bits=$(openssl pkey -pubin -in repo/wired-repo.pub.pem -noout -text | sed -n 's/.*(\([0-9]*\) bit).*/\1/p')
      who=$(printf '%s' "${SIGNED_BY:-Wired Linux}" | sed 's/&/\&amp;/g; s/</\&lt;/g; s/>/\&gt;/g')
      mkdir -p "$WORK/wired-repo/keys"
      cat > "$WORK/wired-repo/keys/$fp.plist" <<EOK
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple Computer//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>public-key</key>
	<data>$(base64 -w0 repo/wired-repo.pub.pem)</data>
	<key>public-key-size</key>
	<integer>${bits:-4096}</integer>
	<key>signature-by</key>
	<string>$who</string>
</dict>
</plist>
EOK
      printf '%s\n' "${URL%/}" > "$WORK/wired-repo/url"
      log "Wired repository: ${URL%/} (key $fp)"
    )
else
    log "No repo/wired-repo.pub.pem: the Wired repository stays disabled (see README)"
fi

# -------------------------------------------------------------- packages ---
# linux-wired: the kernel image (in its modules dir, like Arch) + modules; "preserve" keeps the
# previous version's files on update, and its hooks run wired-kernel (packages/linux-wired/).
# wired-base: Wired's own tools. Unsigned here; publishing re-indexes and signs them.
XB="$CACHE/xbps-static"
KPKGVER=$(make -C "$KSRC" -s kernelversion)
KERNEL_REV=${KERNEL_REV:-$(sed -n "s/^$KPKGVER=//p" kernel/revisions 2>/dev/null | tail -n 1)}
KPKG="linux-wired-${KPKGVER}_${KERNEL_REV:-1}"
BPKG="wired-base-${VERSION_ID}_1"
log "Packaging $KPKG and $BPKG"
mkdir -p "$PKGS" "$WORK/pkg/linux" "$WORK/pkg/base"
rm -f "$PKGS"/linux-wired-*.xbps "$PKGS"/wired-base-*.xbps "$PKGS"/*-repodata

make -C "$KSRC" -s modules_install INSTALL_MOD_PATH="$WORK/pkg/linux/usr" INSTALL_MOD_STRIP=1 DEPMOD="$(command -v depmod)"
rm -f "$WORK/pkg/linux/usr/lib/modules/$KVER/build" "$WORK/pkg/linux/usr/lib/modules/$KVER/source"
install -m644 "$KSRC/arch/x86/boot/bzImage" "$WORK/pkg/linux/usr/lib/modules/$KVER/vmlinuz"
install -m755 packages/linux-wired/INSTALL packages/linux-wired/REMOVE "$WORK/pkg/linux/"
(cd "$PKGS" && "$XB/xbps-create" -q -A x86_64 -n "$KPKG" -p \
    -s "Wired Linux kernel ($KVER): Linux stable with Wired's config" \
    -D "wired-base>=${VERSION_ID}_1 dracut>=0 kmod>=0" \
    -l GPL-2.0-only -H https://github.com/gregkh/linux "$WORK/pkg/linux")

B="$WORK/pkg/base"
install -Dm755 packages/wired-base/wired-kernel "$B/usr/bin/wired-kernel"
install -Dm755 "$W_BIN"                         "$B/usr/local/bin/w"      # Void's procps-ng owns /usr/bin/w
install -Dm755 overlay/usr/bin/fetch            "$B/usr/local/bin/fetch"
install -Dm644 packages/wired-base/dracut.conf  "$B/usr/lib/dracut/dracut.conf.d/10-wired.conf"
install -Dm644 packages/wired-base/profile.sh   "$B/etc/profile.d/wired.sh"
install -Dm644 packages/wired-base/10-wired-ignore.conf "$B/usr/share/xbps.d/10-wired-ignore.conf"
install -m755  packages/wired-base/INSTALL      "$B/INSTALL"
printf 'NAME="Wired Linux"\nVERSION_ID=%s\nBASE="Void Linux (glibc)"\n' "$VERSION_ID" > "$B/usr/lib/wired-release"
if [ -f "$WORK/wired-repo/url" ]; then
    install -Dm644 -t "$B/var/db/xbps/keys" "$WORK"/wired-repo/keys/*.plist
    printf '# The Wired Linux repository (wired-base; signed, key in /var/db/xbps/keys)\nrepository=%s\n' \
        "$(cat "$WORK/wired-repo/url")" > "$B/usr/share/xbps.d/20-wired-repo.conf"
fi
(cd "$PKGS" && "$XB/xbps-create" -q -A x86_64 -n "$BPKG" \
    -s "Wired Linux base: w, fetch, wired-kernel, xbps settings" -D "dracut>=0" \
    -l MIT -H https://repo.lainiwakura.cc "$B")
"$XB/xbps-rindex" -a "$PKGS"/*.xbps >/dev/null
mkdir -p "$WORK/rootfs" "$WORK/iso/boot/grub" "$ROOT/out"

# ---------------------------------------------------------------- rootfs ---
R="$WORK/rootfs"
log "Building root filesystem"
mkdir -p "$R"/{bin,sbin,usr/bin,usr/sbin,etc,proc,sys,dev,tmp,run,root,var/log,mnt}
chmod 1777 "$R/tmp"
cp -a overlay/. "$R/"
# scripts must stay executable even if a copy of the repo lost the bits (init can't run rcS)
chmod 755 "$R/etc/init.d/rcS" "$R/etc/init.d/rcK" "$R/usr/bin/autologin" "$R/usr/bin/fetch"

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
install -Dm755 "$W_BIN"                 "$R/usr/bin/w"          # replaces busybox's 'w'
for x in xbps-install xbps-query xbps-remove; do      # each is ~7 MB static; ship only these
    install -Dm755 "$CACHE/xbps-static/$x" "$R/usr/bin/$x"
done
# Void's repository signing keys (xbps won't trust unknown keys non-interactively)
install -d "$R/var/db/xbps/keys"
install -m644 "$CACHE"/void-keys/*.plist "$R/var/db/xbps/keys/"
# Wired's own repository (key + URL prepared above, before packaging)
if [ -f "$WORK/wired-repo/url" ]; then
    install -m644 "$WORK"/wired-repo/keys/*.plist "$R/var/db/xbps/keys/"
    printf 'URL=%s\n' "$(cat "$WORK/wired-repo/url")" > "$R/etc/wired-repo.conf"
fi
# CA bundle for HTTPS mirrors: only the Mozilla set, never the build machine's local CAs
mkdir -p "$R/etc/ssl/certs"
cat /usr/share/ca-certificates/mozilla/*.crt > "$R/etc/ssl/certs/ca-certificates.crt"
# Wired's packages for wired-install (a local, unsigned repository: kernel + tools)
install -d "$R/usr/lib/wired/repo"
cp "$PKGS"/*.xbps "$PKGS"/x86_64-repodata "$R/usr/lib/wired/repo/"
# kernel modules (stripped) + depmod's index; the live system loads them with BusyBox
# modprobe, wired-install copies them to the installed system for udev and dracut
make -C "$KSRC" -s modules_install INSTALL_MOD_PATH="$R" INSTALL_MOD_STRIP=1 DEPMOD="$(command -v depmod)"
rm -f "$R/lib/modules/$KVER/build" "$R/lib/modules/$KVER/source"
# GPU firmware: the built-in amdgpu driver reads it from here at boot (the initramfs
# is unpacked before drivers probe); wired-install copies what the GPU used
mkdir -p "$R/lib/firmware"
cp -r "$CACHE/fw/amdgpu" "$R/lib/firmware/"
install -m644 "$CACHE/fw/LICENSE.amdgpu" "$R/lib/firmware/LICENSE.amdgpu"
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
cp "$KSRC/arch/x86/boot/bzImage" "$WORK/iso/boot/vmlinuz"

# ------------------------------------------------------------------ GRUB ---
cat > "$WORK/iso/boot/grub/grub.cfg" <<EOF
set timeout=5
set default=0
set color_normal=light-gray/black
set color_highlight=black/magenta
set menu_color_normal=light-gray/black
set menu_color_highlight=black/magenta

insmod all_video
insmod gfxterm
terminal_output gfxterm

menuentry "$PRETTY_NAME" {
    linux  /boot/vmlinuz console=ttyS0,115200 console=tty0 quiet loglevel=3
    initrd /boot/initrd.gz
}
menuentry "$PRETTY_NAME (verbose boot)" {
    linux  /boot/vmlinuz console=ttyS0,115200 console=tty0
    initrd /boot/initrd.gz
}
menuentry "$PRETTY_NAME (safe graphics: nomodeset)" {
    linux  /boot/vmlinuz console=ttyS0,115200 console=tty0 nomodeset
    initrd /boot/initrd.gz
}
if [ "\$grub_platform" = "efi" ]; then
    menuentry "UEFI firmware settings" { fwsetup }
fi
menuentry "Reboot"    { reboot }
menuentry "Power off" { halt }
EOF

log "Creating ISO"
grub-mkrescue -o "$ISO" "$WORK/iso" -- -volid WIRED_LINUX 2>/dev/null

log "Done: $ISO ($(du -h "$ISO" | cut -f1), kernel $KVER)"
log "Packages to publish: $PKGS ($KPKG, $BPKG)"

if [ "${1:-}" = run ]; then
    exec qemu-system-x86_64 -m 1G -cdrom "$ISO" -nic user,model=e1000 \
        -device qemu-xhci -device usb-tablet \
        ${KVM:+-enable-kvm} -serial mon:stdio
fi
