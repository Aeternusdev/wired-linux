#!/bin/bash
set -euo pipefail

ROOT=$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd)
KEY=${KEY:-$(cut -d: -f1 "$ROOT/packages/wired-keyring/wired-trusted")}
REPO_DIR=${REPO_DIR:-$ROOT/out/arch/x86_64}
RCLONE_REMOTE=${RCLONE_REMOTE:-r2:wired-repo}
RCLONE_PATH=${RCLONE_PATH:-arch/x86_64}
DB=wired.db.tar.gz

log() { printf '\033[1;35m==>\033[0m %s\n' "$*"; }
die() { printf 'publish: %s\n' "$*" >&2; exit 1; }

[ -n "$KEY" ] || die "no signing key (packages/wired-keyring/wired-trusted)"
command -v repo-add >/dev/null || die "missing: repo-add (pacman)"
command -v gpg >/dev/null || die "missing: gpg"

if [ "$#" -eq 0 ]; then
    set -- "$ROOT"/out/arch/*.pkg.tar.zst
fi
[ -f "${1:-}" ] || die "no packages to publish (pass them, or build them into out/arch)"

mkdir -p "$REPO_DIR"
for p in "$@"; do
    [ -f "$p" ] || die "not a package: $p"
    # A published file never changes: the CDN in front of R2 caches packages for hours, and
    # pacman caches them for good, so a new build under an old name reaches people as a checksum
    # or signature error. build.sh rebuilds every package, so an unchanged version is skipped.
    if [ -f "$REPO_DIR/${p##*/}" ]; then
        cmp -s "$p" "$REPO_DIR/${p##*/}" ||
            log "already published, kept: ${p##*/} (bump its revision to publish this build)"
        continue
    fi
    cp "$p" "$REPO_DIR/"
    # the signature goes with the file: the build's own, or a new one
    [ ! -f "$p.sig" ] || cp -f "$p.sig" "$REPO_DIR/"
    p="$REPO_DIR/${p##*/}"
    if [ ! -f "$p.sig" ]; then
        log "signing ${p##*/}"
        gpg --batch --yes --default-key "$KEY" --detach-sign "$p"
    fi
done

log "indexing $REPO_DIR"
repo-add -s -v -k "$KEY" "$REPO_DIR/$DB" "$REPO_DIR"/*.pkg.tar.zst

if [ "${DRY_RUN:-}" = 1 ]; then
    log "dry run: would upload $REPO_DIR to $RCLONE_REMOTE/$RCLONE_PATH"
    exit 0
fi
command -v rclone >/dev/null || die "missing: rclone"
log "uploading to $RCLONE_REMOTE/$RCLONE_PATH"
rclone copy --copy-links --exclude '*.old' --exclude '*.old.sig' \
    "$REPO_DIR" "$RCLONE_REMOTE/$RCLONE_PATH"
