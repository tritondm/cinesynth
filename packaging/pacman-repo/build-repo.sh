#!/usr/bin/env bash
# Signs the Arch package(s) in a directory and turns it into a pacman repository "cinesynth".
#   build-repo.sh <dir>
# Needs: gpg with the signing key imported, repo-add (pacman).
# Optional env: GPG_KEY (key id/fingerprint, default: first secret key), GPG_PASSPHRASE.
set -euo pipefail
dir=${1:?usage: build-repo.sh <dir>}
cd "$dir"

key=${GPG_KEY:-$(gpg --batch --list-secret-keys --with-colons | awk -F: '/^fpr:/ {print $10; exit}')}
[[ -n $key ]] || { echo "no GPG secret key found" >&2; exit 1; }

sign() {
  gpg --batch --yes --pinentry-mode loopback --passphrase "${GPG_PASSPHRASE:-}" \
      --local-user "$key" --detach-sign --output "$1.sig" "$1"
}

shopt -s nullglob
pkgs=(*.pkg.tar.zst)
(( ${#pkgs[@]} )) || { echo "no *.pkg.tar.zst in $dir" >&2; exit 1; }

for p in "${pkgs[@]}"; do sign "$p"; done
rm -f cinesynth.db* cinesynth.files*
repo-add cinesynth.db.tar.zst "${pkgs[@]}"   # pacman fetches each <pkg>.sig next to the package

# GitHub release assets cannot be symlinks: ship real copies under the names pacman asks for.
rm -f cinesynth.db cinesynth.files
cp cinesynth.db.tar.zst cinesynth.db
cp cinesynth.files.tar.zst cinesynth.files
for f in cinesynth.db cinesynth.files; do sign "$f"; done
rm -f cinesynth.db.tar.zst cinesynth.files.tar.zst

gpg --batch --armor --export "$key" > cinesynth.asc
echo "$key" > cinesynth.fingerprint
echo "repository ready in $dir (key $key)"
