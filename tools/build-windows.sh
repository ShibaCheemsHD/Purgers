#!/bin/sh
# Compila per Windows e corregge l'exe: MAI consegnare quello grezzo di cargo.
# Uso: tools/build-windows.sh uscita.exe
set -e
cd "$(dirname "$0")/.."
T=${CARGO_TARGET_DIR:-target}
cargo build --release -j4 --target x86_64-pc-windows-gnu
python3 tools/correggi_exe.py "$T/x86_64-pc-windows-gnu/release/purgers.exe" "$1"
