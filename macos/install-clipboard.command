#!/bin/bash
set -eu
app=${1:-/Applications/kvmless.app}
if [[ $# -eq 0 && ! -d "$app" && -d /Applications/FollowKVM.app ]]; then app=/Applications/FollowKVM.app; fi
source="$app/Contents/MacOS/followkvm-clipboard"
dest="$HOME/.local/bin/followkvm-clipboard"
test -x "$source" || { echo "Install kvmless.app in Applications first."; exit 1; }
test ! -e "$dest" && test ! -L "$dest" || { echo "Already installed"; exit 1; }
mkdir -p "$HOME/.local/bin"
ln -s "$source" "$dest"
"$dest" version --test >/dev/null
echo "kvmless clipboard helper ready"
