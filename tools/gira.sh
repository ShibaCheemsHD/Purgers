#!/bin/sh
# Gira una scena di prova e monta il video col suo audio.
# Uso: tools/gira.sh <scena> <cartella> <da> <a> <uscita.mp4> [altre opzioni della scena]
# FPS=60 per le animazioni: a trenta quelle veloci sembrano a scatti; i fotogrammi si contano a sessantesimi.
# Prima: cargo build --release. Circa 2-3 secondi a fotogramma nel container.
set -e
scena=$1; dir=$2; da=$3; a=$4; out=$5; shift 5
fps=${FPS:-30}; quick=--svelto; [ "$fps" = 60 ] && quick=
rm -rf "$dir"; mkdir -p "$dir"
cp target/release/purgers "$dir/gioco"
# a 512 bit, su certi processori del container, il disegno muore con "Illegal instruction"
export LP_NATIVE_VECTOR_WIDTH=256
export VK_ICD_FILENAMES=${VK_ICD_FILENAMES:-/usr/share/vulkan/icd.d/lvp_icd.json}
xvfb-run -a -s "-screen 0 1280x720x24" "$dir/gioco" --prova "$scena" "$dir" --bioma campagna --cielo 10 --nudo $quick \
  --righe "${RIGHE:-720}" --film "$a" --da "$da" --ogni 1 "$@" > "$dir/log.txt" 2>&1 || { grep -m3 panick "$dir/log.txt"; exit 1; }
wav=$(ls "$dir"/*.wav | head -1)
ffmpeg -y -loglevel error -framerate $fps -start_number "$da" -i "$dir/$scena-%03d.png" \
  -ss "$(python3 -c "print($da/$fps)")" -i "$wav" -shortest \
  -c:v libx264 -crf 21 -pix_fmt yuv420p -c:a aac -b:a 128k -movflags +faststart "$out"
ffprobe -v error -show_entries format=duration,size -of csv=p=0 "$out"
