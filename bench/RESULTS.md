# Every idea that was tried

Made by `python bench/table.py`. Percent size **at equal quality**, so -10 means 10% fewer bytes and +10 means 10% more.
"Mean" is over all five measures.

Everything was chosen on the tuning clips. With this many tries the best numbers there are partly luck, so the held-out
clips, which were used for no choice, are the ones to believe. A few clips each: differences of 1-2% mean little.

### AV1 pictures, clips used for tuning, compared with `long`

| Idea | Name | Clips | Mean | NEG | worst 5% | XPSNR | worst 5% | SSIMULACRA2 | CPU s/min |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Settings in use, but preset 0 | `new_small_p0` | 7 | **-23.3** | -17.8 | -22.4 | -23.4 | -30.3 | -22.4 | 501 |
| **In use: preset 1, screen mode, variance boost 2, curve 2** | `new_small` | 7 | **-20.8** | -15.8 | -20.0 | -20.4 | -27.8 | -20.2 | 255 |
| ... + leave out pictures that stay the same | `p1_vfr3` | 7 | **-17.8** | -18.7 | -19.2 | -16.1 | -20.2 | -14.7 | 215 |
| **Preset 1 + screen mode** | `p1_scm1` | 7 | **-17.3** | -17.9 | -19.5 | -15.5 | -19.8 | -14.0 | 220 |
| Preset 1 | `p1` | 7 | **-15.2** | -15.6 | -17.1 | -13.3 | -17.7 | -12.3 | 145 |
| ... + 10 bits per colour | `p1_10bit` | 7 | **-15.1** | -16.9 | -17.8 | -10.9 | -16.1 | -13.7 | 233 |
| Settings in use, but preset 3 | `new_small_p3` | 7 | **-12.6** | -5.6 | -10.3 | -15.3 | -19.7 | -12.0 | 53 |
| libaom, speed 3, screen mode | `aom3_screen` | 7 | **-6.7** | -4.2 | -12.4 | -0.9 | -12.6 | -3.3 | 105 |
| preset 5 scm=1 enable-variance-boost=1 variance-boost-strength=2 variance-boost-curve=2 luminance-qp-bias=25 | `scm1_vb2_c2_lum25` | 7 | **-6.0** | -0.1 | -6.3 | -5.1 | -13.2 | -5.5 | 23 |
| preset 5 scm=1 enable-variance-boost=1 variance-boost-strength=2 variance-boost-curve=2 luminance-qp-bias=10 | `scm1_vb2_c2_lum10` | 7 | **-6.0** | -0.0 | -5.7 | -6.4 | -12.2 | -5.6 | 22 |
| preset 5 scm=1 enable-variance-boost=1 variance-boost-strength=2 variance-boost-curve=2 enable-dlf=2 | `scm1_vb2_c2_dlf2` | 7 | **-5.6** | +0.8 | -3.6 | -7.7 | -11.9 | -5.5 | 22 |
| Settings in use, but preset 5 | `scm1_vb2_c2` | 7 | **-5.0** | +1.1 | -3.0 | -7.2 | -11.1 | -4.7 | 23 |
| preset 5 scm=1 enable-variance-boost=1 variance-boost-strength=3 variance-boost-curve=2 | `scm1_vb3_c2` | 7 | **-4.5** | +1.9 | -2.0 | -7.0 | -12.0 | -3.3 | 22 |
| preset 5 scm=1 enable-variance-boost=1 variance-boost-strength=1 | `scm1_vb1` | 7 | **-3.0** | +1.6 | -1.8 | -5.2 | -7.9 | -1.6 | 20 |
| libaom, speed 3 | `aom3` | 7 | **-2.6** | -0.9 | -5.8 | +2.5 | -8.0 | -1.1 | 85 |
| More bits for flat areas | `varboost1` | 7 | **-1.8** | +3.9 | +0.2 | -3.9 | -6.9 | -2.1 | 20 |
| More bits for dark areas | `lumbias` | 7 | **-1.7** | -1.2 | -5.6 | +1.3 | -2.6 | -0.5 | 19 |
| Always treat it as a screen recording | `scm1` | 6 | **-1.6** | -2.1 | -1.3 | -1.7 | -1.7 | -1.2 | 20 |
| More loop filter search | `dlf2` | 7 | **-0.7** | -0.2 | -0.4 | -0.5 | -1.4 | -1.1 | 18 |
| Never treat it as a screen recording | `scm0` | 6 | **-0.6** | +0.2 | +0.1 | -0.2 | -0.1 | -3.2 | 18 |
| preset 5 scm=1 enable-variance-boost=1 variance-boost-strength=2 | `scm1_vb2` | 7 | **-0.2** | +7.8 | +2.6 | -4.1 | -8.4 | +1.1 | 22 |
| Weaker temporal filter | `tfs1` | 7 | **-0.1** | +0.4 | +0.4 | -0.5 | -0.0 | -0.8 | 17 |
| Better full pictures | `keyq-24` | 7 | **+0.0** | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 | 18 |
| Fewer bits for colour | `chroma+6` | 7 | **+0.0** | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 | 17 |
| Look 120 pictures ahead | `look120` | 7 | **+0.0** | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 | 18 |
| Other screen detection | `scm3` | 7 | **+0.0** | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 | 18 |
| Preset 5, full pictures only where needed | `long` | 7 | **+0.0** | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 | 18 |
| Quantisation matrices, weaker | `qm8` | 7 | **+0.0** | +0.3 | -0.6 | +0.6 | -0.4 | +0.2 | 19 |
| preset 5 scm=1 enable-variance-boost=1 variance-boost-strength=2 variance-octile=4 | `scm1_vb2_o4` | 7 | **+0.0** | +7.2 | +0.2 | -1.3 | -8.3 | +2.4 | 24 |
| Softer loop filter | `sharp-1` | 7 | **+0.0** | +0.1 | +0.2 | -0.2 | -0.5 | +0.5 | 17 |
| AV1 super-resolution | `superres` | 7 | **+0.1** | +0.1 | +0.3 | -0.1 | -0.1 | +0.1 | 24 |
| Even out quality between picture levels | `qpcomp1` | 7 | **+0.1** | +1.9 | -1.4 | +1.5 | -0.8 | -0.4 | 17 |
| Keep more texture | `acbias1` | 7 | **+0.5** | +0.3 | +0.8 | -0.2 | +0.1 | +1.6 | 20 |
| Leave out pictures that hardly change | `vfr1` | 7 | **+0.8** | +1.6 | -4.1 | +1.3 | +0.4 | +4.7 | 16 |
| Sharper loop filter | `sharp1` | 7 | **+1.3** | +0.1 | -0.2 | +0.1 | +0.1 | +6.2 | 18 |
| Overlay pictures | `overlay` | 7 | **+1.5** | +1.2 | +0.5 | +0.9 | +0.9 | +3.8 | 18 |
| Shorter first group | `startmg4` | 7 | **+1.6** | +2.8 | +2.7 | +1.1 | +0.7 | +0.5 | 18 |
| preset 5 scm=1 enable-variance-boost=1 variance-boost-strength=3 | `scm1_vb3` | 7 | **+1.6** | +11.1 | +5.6 | -2.6 | -8.6 | +2.6 | 23 |
| Tune for the eye (VQ) | `tune0` | 7 | **+1.7** | +1.3 | +1.7 | +1.1 | +2.5 | +2.0 | 18 |
| Tune for SSIM | `tune2` | 7 | **+2.2** | +7.2 | +4.1 | +1.3 | -1.3 | -0.5 | 19 |
| Quantisation matrices | `qm0` | 7 | **+2.3** | +2.5 | +0.8 | +3.7 | +1.9 | +2.4 | 19 |
| Shorter picture groups | `hl4` | 7 | **+2.4** | +4.4 | -1.6 | +6.2 | -1.4 | +4.3 | 18 |
| No temporal filter | `tf0` | 7 | **+5.1** | +5.4 | +3.4 | +6.4 | +4.0 | +6.3 | 18 |
| 540p instead of 720p | `h540` | 6 | **+10.2** | +13.8 | -0.3 | +23.3 | +10.4 | +3.8 | 13 |
| Tune for still pictures (MS-SSIM) | `tune4` | 7 | **+11.0** | +17.2 | +22.4 | +3.9 | +6.1 | +5.6 | 21 |
| 630p instead of 720p | `h630` | 7 | **+12.1** | +24.7 | +4.0 | +11.2 | +11.3 | +9.5 | 15 |
| No adaptive quantisation | `aq0` | 7 | **+15.2** | +18.8 | -1.2 | +34.6 | +12.7 | +11.1 | 13 |
| Before this work: preset 5, a full picture every 30 s | `today` | 7 | **+17.8** | +17.5 | +20.4 | +17.1 | +16.0 | +17.8 | 19 |
| Remove noise over time | `hqt2` | 7 | **+21.9** | +19.3 | +9.5 | +33.3 | +27.2 | +19.9 | 19 |
| Remove noise over time, stronger | `hqt4` | 7 | **+24.2** | +19.6 | +10.9 | +39.1 | +30.5 | +21.1 | 20 |

### H.264 pictures, clips used for tuning, compared with `h264_today`

| Idea | Name | Clips | Mean | NEG | worst 5% | XPSNR | worst 5% | SSIMULACRA2 | CPU s/min |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| VP9 | `vp9` | 7 | **-32.5** | -36.5 | -37.8 | -28.9 | -33.2 | -26.1 | 39 |
| Smallest, but faint lines disappear | `h264_final_aq06` | 7 | **-29.9** | -34.3 | -31.6 | -28.6 | -27.2 | -27.8 | 17 |
| preset veryslow ref=5 chroma-qp-offset=-3 psy=0 aq-strength=0.7 qcomp=0.5 | `h264_final_aq07_q5` | 7 | **-29.1** | -34.7 | -27.2 | -30.5 | -26.3 | -27.1 | 18 |
| preset veryslow ref=5 chroma-qp-offset=-3 psy=0 aq-strength=0.8 | `h264_final_aq08` | 7 | **-28.7** | -30.8 | -28.4 | -28.9 | -27.7 | -27.9 | 17 |
| preset veryslow ref=5 chroma-qp-offset=-3 psy=0 aq-strength=0.8 ipratio=1.7 | `h264_final_aq08_ip17` | 7 | **-28.7** | -30.8 | -28.2 | -28.9 | -27.6 | -27.8 | 17 |
| ... + no psychovisual tricks | `h264_nopsy` | 7 | **-27.9** | -30.2 | -26.6 | -28.5 | -27.3 | -26.7 | 23 |
| The same with High profile, which Android does not promise | `h264_new_a8p3` | 7 | **-27.1** | -27.8 | -25.9 | -27.9 | -27.6 | -26.4 | 19 |
| The same with High profile, which Android does not promise | `h264_new` | 7 | **-27.1** | -27.8 | -25.9 | -27.9 | -27.6 | -26.4 | 19 |
| preset veryslow ref=5 chroma-qp-offset=-3 psy=0 chroma-qp-offset=0 | `h264_final_c0` | 7 | **-26.9** | -29.1 | -26.1 | -27.0 | -26.7 | -25.7 | 17 |
| preset veryslow ref=5 chroma-qp-offset=-3 psy=0 | `h264_final` | 7 | **-26.3** | -26.4 | -23.2 | -27.9 | -27.2 | -27.0 | 17 |
| preset veryslow ref=5 chroma-qp-offset=-3 psy=0 deblock=1,1 | `h264_final_deblock1` | 7 | **-26.1** | -26.0 | -23.3 | -27.7 | -27.0 | -26.6 | 17 |
| preset veryslow ref=5 chroma-qp-offset=-3 aq-strength=0.8 psy-rd=0.6,0 | `h264_new_a8p6` | 7 | **-25.2** | -26.6 | -24.6 | -25.7 | -25.3 | -23.7 | 19 |
| **In use: veryslow, Main, 5 references, better colour, weak tricks** | `h264_new_main` | 7 | **-24.0** | -23.9 | -21.4 | -25.2 | -24.8 | -24.4 | 18 |
| preset veryslow ref=5 chroma-qp-offset=-3 psy-rd=0.6,0 | `h264_new_a10p6` | 7 | **-22.3** | -20.9 | -19.1 | -23.7 | -23.8 | -23.9 | 20 |
| ... + more bits for dark areas | `h264_aq3` | 7 | **-21.5** | -24.9 | -20.9 | -21.8 | -19.1 | -20.9 | 26 |
| ... + 9 references, 8 B-pictures | `h264_ref9` | 7 | **-21.3** | -23.3 | -21.1 | -20.8 | -20.2 | -21.0 | 24 |
| ... + veryslow, 5 references | `h264_veryslow` | 7 | **-20.2** | -22.3 | -20.1 | -19.7 | -19.2 | -19.8 | 20 |
| veryslow, 5 references, slightly better colour | `h264_c3` | 7 | **-19.0** | -18.0 | -16.1 | -20.3 | -20.1 | -20.4 | 21 |
| ... + no adaptive quantisation | `h264_aq0` | 7 | **-18.9** | -38.5 | -33.5 | -8.0 | -7.0 | -7.6 | 22 |
| preset veryslow ref=5 chroma-qp-offset=-3 psy-rd=1.0,0 | `h264_new_a10p10` | 7 | **-18.7** | -17.8 | -15.8 | -20.1 | -20.0 | -19.9 | 20 |
| preset veryslow ref=5 chroma-qp-offset=-3 psy=0 qcomp=0.8 | `h264_final_qcomp8` | 7 | **-16.5** | -12.2 | -19.5 | -13.7 | -19.2 | -17.9 | 18 |
| veryslow, 5 references, better colour | `h264_c6` | 7 | **-14.4** | -10.3 | -7.9 | -18.5 | -18.9 | -16.6 | 21 |
| ... + High profile | `h264_high` | 7 | **-13.7** | -14.7 | -14.5 | -12.7 | -13.2 | -13.6 | 11 |
| Full pictures only where needed | `h264_long` | 7 | **-8.8** | -9.1 | -8.5 | -8.5 | -8.7 | -9.5 | 10 |
| veryslow, 5 references, much better colour | `h264_c9` | 7 | **-6.4** | +1.7 | +5.0 | -13.8 | -14.8 | -9.9 | 21 |
| Before this work: slow, Main, a full picture every 30 s | `h264_today` | 7 | **+0.0** | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 | 11 |
| preset veryslow ref=5 chroma-qp-offset=-3 psy=0 aq-strength=0.8 pbratio=1.2 (stopped early, few clips) | `h264_final_aq08_pb12` | 2 | **-33.8** | -35.5 | -33.3 | -33.3 | -34.0 | -32.8 | 20 |

### AV1 pictures, held-out clips, compared with `today`

| Idea | Name | Clips | Mean | NEG | worst 5% | XPSNR | worst 5% | SSIMULACRA2 | CPU s/min |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **In use: preset 1, screen mode, variance boost 2, curve 2** | `new_small` | 5 | **-32.7** | -28.1 | -29.2 | -32.1 | -37.5 | -36.4 | 667 |
| **Preset 1 + screen mode** | `p1_scm1` | 5 | **-32.1** | -30.2 | -30.8 | -30.6 | -34.0 | -34.8 | 570 |
| Before this work: preset 5, a full picture every 30 s | `today` | 5 | **+0.0** | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 | 38 |

### H.264 pictures, held-out clips, compared with `h264_today`

| Idea | Name | Clips | Mean | NEG | worst 5% | XPSNR | worst 5% | SSIMULACRA2 | CPU s/min |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| preset veryslow ref=5 chroma-qp-offset=-3 psy=0 | `h264_final` | 5 | **-22.9** | -22.0 | -23.1 | -22.9 | -24.2 | -22.2 | 34 |
| The same with High profile, which Android does not promise | `h264_new_a8p3` | 5 | **-21.9** | -21.2 | -21.5 | -21.8 | -23.4 | -21.4 | 36 |
| The same with High profile, which Android does not promise | `h264_new` | 5 | **-21.9** | -21.2 | -21.5 | -21.8 | -23.4 | -21.4 | 36 |
| **In use: veryslow, Main, 5 references, better colour, weak tricks** | `h264_new_main` | 5 | **-18.7** | -17.0 | -17.2 | -19.3 | -21.6 | -18.4 | 34 |
| Before this work: slow, Main, a full picture every 30 s | `h264_today` | 5 | **+0.0** | +0.0 | +0.0 | +0.0 | +0.0 | +0.0 | 20 |

### Voice, clips used for tuning

The word columns are the middle clip, not the average, because the speech recogniser sometimes gets stuck. They leave out
`art`, where nobody speaks English. Differences of a few percent there mean nothing. `full` includes tones above 8 kHz.

```
config                  clips kB+index  kbps pkt/min  ViSQOL  full  PESQ  ESTOI  words wrong %  in noise %
opus9                       6     63.9   8.0     938    3.46  2.03  3.10  0.866            3.7         5.4
opus10_f120                 6     66.2   8.6     469    3.55  2.03  2.90  0.870            3.8         5.4
opus10_16k                  6     66.3   8.6     469    3.52  1.98  2.90  0.870            2.1         6.3
opus10_level                6     66.6   8.6     469    3.59  2.01  2.83  0.868            3.9         4.3
opus10_denoise              6     66.8   8.7     469    3.00  1.96  2.87  0.871            2.9         5.4
opus10_cbr                  6     70.3   9.4     938    3.66  2.02  3.15  0.883            3.8         5.9
opus10                      6     70.8   8.9     938    3.72  2.03  3.41  0.889            3.9         5.9
opus11_gate                 6     75.5   9.6     938    3.73  2.00  3.23  0.897            2.9         5.4
opus12_dtx                  6     75.6   9.8     469    3.56  1.94  2.82  0.891            2.1         8.4
opus11_hp60                 6     77.3   9.8     938    3.92  2.02  3.59  0.902            3.3         7.1
opus11                      6     77.4   9.8     938    3.89  2.02  3.65  0.906            3.8         7.1
opus11_cbr                  6     77.8  10.4     938    3.86  2.02  3.45  0.903            3.7         7.1
opus11_level60              6     78.0   9.9     938    3.91  2.02  3.52  0.903            3.3         5.0
opus10_f20                  6     78.8   9.0    2812    3.56  2.03  3.27  0.878            3.7         5.0
opus12_f120                 6     78.9  10.3     469    3.86  2.04  3.41  0.905            2.9         5.9
opus12_level                6     79.3  10.3     469    3.90  2.02  3.24  0.901            3.3         5.0
opus12_gate                 6     82.0  10.4     938    3.83  2.00  3.37  0.909            3.3         6.3
opus12_hp60                 6     84.1  10.7     938    3.98  2.02  3.73  0.914            2.9         5.4
opus12                      6     84.2  10.7     938    3.97  2.03  3.78  0.917            3.3         7.9
opus12_cbr                  6     84.4  11.3     938    3.96  2.03  3.63  0.916            3.3         6.7
opus13                      6     88.3  11.3     938    3.75  2.67  3.39  0.892            3.7         5.9
opus13_wb                   6     90.7  11.6     938    4.07  2.03  3.96  0.930            2.9         5.9
opus13_cbr                  6     91.9  12.3     938    4.01  2.02  3.79  0.927            3.8         7.1
xheaac12                    6     92.8  12.0     703    3.97  4.03  3.42  0.907            3.3         6.3
opus14                      6     94.1  12.1     938    3.74  4.07  3.28  0.889            3.3         5.9
today                       6    106.0  13.6     938    3.94  4.09  3.63  0.914            3.8         5.9
heaac16                     6    110.2  14.2     880    3.89  2.75  3.42  0.942            2.9         3.7
opus16_wb                   6    111.6  14.4     938    4.19  2.03  4.20  0.952            3.3         6.7
xheaac16                    6    122.8  16.0     703    4.18  3.65  3.73  0.940            2.1         3.8
aac18                       6    129.4  16.8     880    3.81  1.96  3.32  0.948            1.8         6.7
aac18_24k                   6    130.3  16.7    1319    4.03  2.08  3.24  0.935            2.5         6.3
aac18_c7                    6    131.1  16.8    1319    4.02  1.90  3.39  0.947            2.1         6.3
aac18_c6                    6    131.3  16.8    1319    3.58  1.85  3.36  0.952            2.5         6.7
aac19_c7                    6    138.1  17.7    1319    4.07  1.90  3.53  0.955            1.8         6.3
aac20_gate                  6    142.9  18.4    1319    3.95  2.05  3.12  0.942            3.4         5.9
aac20_c9                    6    144.2  18.5    1319    4.09  2.31  3.40  0.946            2.9         6.7
aac20_level                 6    144.3  18.6    1212    4.10  2.04  3.47  0.955            3.4         3.8
aac20_24k                   6    144.9  18.6    1319    4.12  2.09  3.53  0.953            2.9         6.3
aac20_nopns                 6    145.1  18.6    1319    4.09  2.09  3.48  0.947            2.5         6.7
aac20_c7                    6    145.2  18.7    1319    4.11  1.90  3.65  0.962            2.1         6.3
aac20_fast                  6    146.9  18.9    1319    2.80  2.03  2.29  0.841            1.3         4.9
aac24_today                 6    171.6  22.2    1319    4.14  2.82  3.62  0.957            3.3         5.4
source                      6   5400.6 719.7     659    4.62  4.73  4.64  1.000            2.1         5.4
```

### Voice, held-out clips

The word columns are the middle clip, not the average, because the speech recogniser sometimes gets stuck. They leave out
`art`, where nobody speaks English. Differences of a few percent there mean nothing. `full` includes tones above 8 kHz.

```
config                  clips kB+index  kbps pkt/min  ViSQOL  full  PESQ  ESTOI  words wrong %  in noise %
opus11                      4     78.6   9.9    1001    3.71  3.01  3.68  0.906            4.6         8.7
opus12                      4     85.5  10.9    1001    3.83  3.01  3.87  0.919            2.9         8.8
xheaac12                    4     92.8  12.0     703    3.79  4.27  3.49  0.908            5.3        11.2
today                       4    110.4  14.2    1001    3.79  4.20  3.69  0.916            5.3        10.7
aac18_c7                    4    133.0  17.0    1407    3.86  2.78  3.25  0.940            5.6        10.2
aac20_24k                   4    146.7  18.8    1407    3.94  3.04  3.40  0.947            2.9         9.6
aac20_c7                    4    147.2  18.9    1407    3.99  2.79  3.50  0.957            4.5         7.4
music24                     4    163.6  21.3    1001    4.02  4.39  4.16  0.952            2.7         6.1
aac24_today                 4    173.8  22.4    1407    3.94  3.82  3.48  0.950            3.1         8.9
music32                     4    218.0  28.5    1001    4.11  4.41  4.34  0.967            3.4         8.5
music32_f20                 4    244.5  31.0    3001    4.15  4.41  4.41  0.972            3.5         7.1
music40                     4    272.0  35.7    1001    4.15  4.48  4.43  0.976            3.5         7.5
music40_f20                 2    317.7  40.8    3001    4.45  4.48  4.51  0.989            7.2        11.8
music48                     4    328.4  43.2    1001    4.22  4.49  4.47  0.982            3.9         7.8
source                      4   5762.8 768.0     703    4.46  4.73  4.64  1.000            4.2         8.8
```
