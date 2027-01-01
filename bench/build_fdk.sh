#!/bin/bash
# Linux only (WSL): builds Fraunhofer's HE-AAC and xHE-AAC libraries and their example encoders.
# Only for the sound experiments; the converter does not need this. Result: ~/lessonbench/{aacenc,xheenc}
mkdir -p ~/lessonbench; cd ~/lessonbench
[ -d fdk-aac ] || git clone -q --depth 1 https://github.com/mstorsjo/fdk-aac.git
cd fdk-aac
build() { # source folder, object folder
  rm -rf $2; mkdir -p $2
  I="-I$1 $(find $1 -name '*.h' -printf '-I%h\n' | sort -u | tr '\n' ' ')"
  grep -oE '[A-Za-z0-9_/.-]+\.(cpp|c)\b' CMakeLists.txt | sort -u | while read f; do [ -f $1/$f ] && echo $f; done > $2/list
  xargs -P 5 -I{} sh -c 'case {} in *.c) C=gcc;; *) C=g++;; esac; $C -O2 -w '"$I"' -c '$1'/{} -o '$2'/$(echo {} | tr / _).o' < $2/list 2>&1 | grep -E "error" | head -4
  echo "$1: $(wc -l < $2/list) sources, $(ls $2/*.o | wc -l) objects"
}
[ -x ~/lessonbench/aacenc ] || build cpp o; build xhe-aac ox
gcc -O2 -w -c wavreader.c -o wr.o
gcc -O2 -w -Icpp -Icpp/libSYS/include -Icpp/libAACenc/include -I. -c aac-enc.c -o ae.o && g++ ae.o wr.o o/*.o -o ~/lessonbench/aacenc -lm 2>&1 | grep -E "undefined|error" | sort -u | head -5
gcc -O2 -w -Ixhe-aac $(find xhe-aac -name "*.h" -printf "-I%h\n" | sort -u) -I. -c xhe-aac-enc.c -o xe.o && g++ xe.o wr.o ox/*.o -o ~/lessonbench/xheenc -lm 2>&1 | grep -E "undefined|error" | sort -u | head -5
gcc -O2 -w -Icpp -Icpp/libSYS/include -Icpp/libAACdec/include -c "$(dirname "$0")/loasdec.c" -o ld.o && g++ ld.o o/*.o -o ~/lessonbench/loasdec -lm
ls -la ~/lessonbench/*enc ~/lessonbench/loasdec
