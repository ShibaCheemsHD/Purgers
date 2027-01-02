#!/bin/sh
# Compila per Windows e corregge l'exe: MAI consegnare quello grezzo di cargo.
# Uso: tools/build-windows.sh uscita.exe
set -e
cd "$(dirname "$0")/.."
T=${CARGO_TARGET_DIR:-target}
# Tutto il gioco ottimizzato insieme (LTO) e non a pezzi: la simulazione costa circa un quarto in meno (misurato il 2/1 con
# `passi_lenti`, 60 nemici). Costa circa un quarto d'ora di compilazione, perciò solo qui; `SVELTO=1` la salta, solo per prova.
if [ -z "$SVELTO" ]; then
  export CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
  T=$T/spinta
  export CARGO_TARGET_DIR=$T
fi
cargo build --release -j4 --target x86_64-pc-windows-gnu
python3 tools/correggi_exe.py "$T/x86_64-pc-windows-gnu/release/purgers.exe" "$1"
