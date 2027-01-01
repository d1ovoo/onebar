// Decodes a LOAS file (what xheenc writes) to WAV with Fraunhofer's decoder. Experiment only; built by build_fdk.sh.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "libAACdec/include/aacdecoder_lib.h"
static void w32(FILE *f, unsigned v) { fwrite(&v, 4, 1, f); }
static void w16(FILE *f, unsigned v) { unsigned short s = v; fwrite(&s, 2, 1, f); }
static void header(FILE *f, int rate, int ch, unsigned bytes) {
  fseek(f, 0, SEEK_SET); fwrite("RIFF", 1, 4, f); w32(f, 36 + bytes); fwrite("WAVEfmt ", 1, 8, f); w32(f, 16);
  w16(f, 1); w16(f, ch); w32(f, rate); w32(f, rate * ch * 2); w16(f, ch * 2); w16(f, 16); fwrite("data", 1, 4, f); w32(f, bytes);
}
int main(int argc, char **argv) {
  FILE *in = fopen(argv[1], "rb"), *out = fopen(argv[2], "wb");
  HANDLE_AACDECODER d = aacDecoder_Open(TT_MP4_LOAS, 1);
  unsigned char buf[8192 + 3]; static short pcm[8 * 4096]; unsigned total = 0, bits = 0, frames = 0; int rate = 0, ch = 0;
  header(out, 48000, 1, 0);
  while (fread(buf, 1, 3, in) == 3) {
    unsigned n = ((buf[1] & 0x1f) << 8) | buf[2]; if (fread(buf + 3, 1, n, in) != n) break;
    unsigned char *p = buf; unsigned size = n + 3, valid = size;
    aacDecoder_Fill(d, &p, &size, &valid);
    while (aacDecoder_DecodeFrame(d, pcm, sizeof pcm / 2, 0) == AAC_DEC_OK) {
      CStreamInfo *s = aacDecoder_GetStreamInfo(d); rate = s->sampleRate; ch = s->numChannels;
      fwrite(pcm, 2, s->frameSize * ch, out); total += s->frameSize * ch * 2; frames++;
    }
  }
  CStreamInfo *s = aacDecoder_GetStreamInfo(d);
  header(out, rate, ch, total); fclose(out);
  printf("%d Hz, %d channels, %u frames, object type %d, bitrate %d\n", rate, ch, frames, s ? s->aot : -1, s ? s->bitRate : -1);
}
