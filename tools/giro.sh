#!/bin/bash
# Un giro di controllo in un comando solo: compila, fa girare una scena e ne mette i fotogrammi su un foglio.
#   tools/giro.sh compila                       solo errori ed esito
#   tools/giro.sh scena <nome> <cartella> [...] parte in sottofondo (prende l'ultimo eseguibile)
#   tools/giro.sh foglio <cartella> <uscita.jpg> [colonne] [larghezza] [nomi...]
export MALLOC_ARENA_MAX=2 MALLOC_MMAP_THRESHOLD_=65536 MALLOC_TRIM_THRESHOLD_=131072 DISPLAY=${DISPLAY:-:7} MESA_SHADER_CACHE_DIR=${MESA_SHADER_CACHE_DIR:-/tmp/shader-nuovi}
cd "$(dirname "$0")/.." || exit 1
G=${G:-gioco}   # G=altro: una seconda scena accanto alla prima
case $1 in
compila)
    cargo build --release > /tmp/build.log 2>&1
    grep -E '^error' -A7 /tmp/build.log | head -${2:-60}
    tail -1 /tmp/build.log ;;
scena)
    n=$2; d=$3; shift 3
    pkill -x giro-$G; mkdir -p "$d"; rm -f "$d"/*.png
    rm -f /tmp/giro-$G; cp target/release/purgers /tmp/giro-$G
    setsid timeout 6000 /tmp/giro-$G --prova "$n" "$d" "$@" > "$d/log.txt" 2>&1 & ;;
foglio)
    d=$2; o=$3; c=${4:-2}; w=${5:-800}; shift 5
    python3 - "$d" "$o" "$c" "$w" "$@" <<'PY'
import sys,glob,os
from PIL import Image
d,o,c,w=sys.argv[1],sys.argv[2],int(sys.argv[3]),int(sys.argv[4])
f=sorted(glob.glob(d+'/*.png'),key=lambda p:int(p.rsplit('-',1)[1][:-4]))
if sys.argv[5:]: f=[p for p in f if p.rsplit('-',1)[1][:-4] in sys.argv[5:]]
i=[Image.open(p).convert('RGB') for p in f]
h=int(w*i[0].height/i[0].width)
s=Image.new('RGB',(w*c,h*((len(i)+c-1)//c)))
for k,m in enumerate(i): s.paste(m.resize((w,h),Image.LANCZOS),(k%c*w,k//c*h))
s.save(o,quality=88); print(' '.join(os.path.basename(p) for p in f))
PY
;;
esac
