#!/usr/bin/env bash
# Installs the built Audio Unit and runs Apple's validation.
set -euo pipefail
folder="$HOME/Library/Audio/Plug-Ins/Components"
mkdir -p "$folder"
rm -rf "$folder/Polysat.component"
cp -R target/bundled/Polysat.component "$folder/"
# It keeps a list of components, and would not see the new one.
killall -9 AudioComponentRegistrar || true
auval -strict -v aufx Psat Zrsz | tee target/auval.log
grep -q "AU VALIDATION SUCCEEDED" target/auval.log
