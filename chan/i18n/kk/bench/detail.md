### Linux x86_64

#### Linux x86_64 · 4 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 28.7 | crossfire | 35.1 | 1.2 |
| chan/mpmc16_b100 | hio-chan | 274.8 | crossfire | 238.9 | 0.9 |
| chan/mpmc16_unbounded | hio-chan | 40.7 | crossbeam | 45.1 | 1.1 |
| chan/mpmc2_b100 | hio-chan | 165.2 | crossbeam | 164 | 1 |
| chan/mpmc2_unbounded | hio-chan | 72.4 | kanal | 34.1 | 0.5 |
| chan/mpmc4_b100 | hio-chan | 275.6 | crossbeam | 195.4 | 0.7 |
| chan/mpmc4_unbounded | hio-chan | 52.7 | kanal | 33.8 | 0.6 |
| chan/mpmc8_b100 | hio-chan | 246.8 | crossbeam | 221.6 | 0.9 |
| chan/mpmc8_unbounded | hio-chan | 45.7 | kanal | 35.8 | 0.8 |
| chan/mpsc1_b100 | hio-chan | 60.2 | crossfire | 51.2 | 0.9 |
| chan/mpsc1_unbounded | hio-chan | 60.5 | kanal | 30.8 | 0.5 |
| chan/mpsc16_b100 | hio-chan | 317.1 | crossfire | 168.7 | 0.5 |
| chan/mpsc16_unbounded | hio-chan | 15.5 | kanal | 33.4 | 2.2 |
| chan/mpsc2_b100 | hio-chan | 159.1 | crossfire | 125.6 | 0.8 |
| chan/mpsc2_unbounded | hio-chan | 15.3 | kanal | 31.1 | 2 |
| chan/mpsc4_b100 | hio-chan | 287.4 | crossfire | 155.8 | 0.5 |
| chan/mpsc4_unbounded | hio-chan | 14.5 | kanal | 31.3 | 2.2 |
| chan/mpsc8_b100 | hio-chan | 285.6 | crossfire | 196.2 | 0.7 |
| chan/mpsc8_unbounded | hio-chan | 13.1 | kanal | 40 | 3 |
| chan/multiplex4 | hio-chan | 29.5 | crossfire | 44.9 | 1.5 |
| chan/oneshot_rt | hio-chan | 331 | crossfire | 336.5 | 1 |
| chan/rt_mpmc4_b100 | hio-chan | 49.6 | kanal | 43.9 | 0.9 |
| chan/rt_mpsc4_b100 | hio-chan | 40.3 | kanal | 41.7 | 1 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 39.9 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 27.5 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 200.1 | kanal | 133.1 | 0.7 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 2,045.5 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 44.5 | kanal | 63 | 1.4 |
| chan/rt_oneshot | hio-chan | 120.9 | tokio | 412.3 | 3.4 |
| chan/rt_select4_rr | hio-chan | 81.2 | kanal | 63.1 | 0.8 |
| chan/rt_select4_typed_rr | hio-chan | 83.4 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 27.8 | crossfire | 36.2 | 1.3 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 27.6 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 16 | - | - | - |
| chan/rt_spsc_park | hio-chan | 141.7 | kanal | 115.9 | 0.8 |
| chan/rt_spsc_park_asym | hio-chan-asym | 1,915.9 | - | - | - |
| chan/select4_bias | hio-chan | 78.4 | crossfire | 47.6 | 0.6 |
| chan/select4_rand | hio-chan | 105.3 | crossfire | 74.1 | 0.7 |
| chan/select4_rr | hio-chan | 145.5 | crossfire | 61.9 | 0.4 |
| chan/spsc_b100 | hio-chan | 71.6 | crossfire | 61.7 | 0.9 |
| chan/spsc_one | hio-chan | 303.3 | crossbeam | 585.3 | 1.9 |
| chan/spsc_unbounded | hio-chan | 11.5 | kanal | 33.3 | 2.9 |
| chan/wg10k | hio-chan-inline | 93,753.1 | crossfire-inline | 138,139.8 | 1.5 |

#### Linux x86_64 · 8 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 31.9 | crossfire | 25 | 0.8 |
| chan/mpmc16_b100 | hio-chan | 230.3 | kanal | 178.1 | 0.8 |
| chan/mpmc16_unbounded | hio-chan | 62 | kanal | 30.1 | 0.5 |
| chan/mpmc2_b100 | hio-chan | 130.4 | crossfire | 71.2 | 0.5 |
| chan/mpmc2_unbounded | hio-chan | 60 | kanal | 21.5 | 0.4 |
| chan/mpmc4_b100 | hio-chan | 192.9 | crossfire | 119.9 | 0.6 |
| chan/mpmc4_unbounded | hio-chan | 58.2 | kanal | 21.7 | 0.4 |
| chan/mpmc8_b100 | hio-chan | 235.6 | crossbeam | 182 | 0.8 |
| chan/mpmc8_unbounded | hio-chan | 50.4 | kanal | 24.9 | 0.5 |
| chan/mpsc1_b100 | hio-chan | 205.7 | crossbeam | 41.8 | 0.2 |
| chan/mpsc1_unbounded | hio-chan | 30 | kanal | 19.1 | 0.6 |
| chan/mpsc16_b100 | hio-chan | 171.5 | crossfire | 139.9 | 0.8 |
| chan/mpsc16_unbounded | hio-chan | 65.6 | kanal | 24.8 | 0.4 |
| chan/mpsc2_b100 | hio-chan | 205.9 | crossbeam | 72.7 | 0.4 |
| chan/mpsc2_unbounded | hio-chan | 84.3 | kanal | 26.5 | 0.3 |
| chan/mpsc4_b100 | hio-chan | 156.1 | crossfire | 132 | 0.8 |
| chan/mpsc4_unbounded | hio-chan | 83.8 | crossfire | 20.2 | 0.2 |
| chan/mpsc8_b100 | hio-chan | 173.9 | crossfire | 178.6 | 1 |
| chan/mpsc8_unbounded | hio-chan | 71.1 | crossfire | 22.7 | 0.3 |
| chan/multiplex4 | hio-chan | 16.7 | crossfire | 26.4 | 1.6 |
| chan/oneshot_rt | hio-chan | 256.3 | crossfire | 229.7 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 39.2 | kanal | 32.9 | 0.8 |
| chan/rt_mpsc4_b100 | hio-chan | 34.9 | crossfire | 29.2 | 0.8 |
| chan/rt_multiplex4 | hio-chan | 35.1 | kanal | 46 | 1.3 |
| chan/rt_oneshot | hio-chan | 166.4 | tokio | 232.5 | 1.4 |
| chan/rt_select4_rr | hio-chan | 77.4 | kanal | 46.1 | 0.6 |
| chan/rt_spsc_b100 | hio-chan | 32.1 | crossfire | 25 | 0.8 |
| chan/select4_bias | hio-chan | 66.2 | crossfire | 98.9 | 1.5 |
| chan/select4_rand | hio-chan | 129.2 | crossfire | 86.1 | 0.7 |
| chan/select4_rr | hio-chan | 192.2 | crossfire | 128.3 | 0.7 |
| chan/spsc_b100 | hio-chan | 26 | crossfire | 34.4 | 1.3 |
| chan/spsc_one | hio-chan | 408 | crossbeam | 177.5 | 0.4 |
| chan/spsc_unbounded | hio-chan | 17.1 | kanal | 19.3 | 1.1 |
| chan/wg10k | hio-chan-inline | 55,191 | crossfire-inline | 57,493.3 | 1 |

#### Linux x86_64 · 8 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 25.4 | crossfire | 30.3 | 1.2 |
| chan/mpmc16_b100 | hio-chan | 61.7 | kanal | 145.9 | 2.4 |
| chan/mpmc16_unbounded | hio-chan | 127.1 | kanal | 44.4 | 0.3 |
| chan/mpmc2_b100 | hio-chan | 138.5 | crossfire | 79.8 | 0.6 |
| chan/mpmc2_unbounded | hio-chan | 45.3 | kanal | 32.1 | 0.7 |
| chan/mpmc4_b100 | hio-chan | 62.2 | crossbeam | 105.6 | 1.7 |
| chan/mpmc4_unbounded | hio-chan | 30.9 | kanal | 40.4 | 1.3 |
| chan/mpmc8_b100 | hio-chan | 81.6 | crossbeam | 135.6 | 1.7 |
| chan/mpmc8_unbounded | hio-chan | 32.2 | kanal | 36.9 | 1.1 |
| chan/mpsc1_b100 | hio-chan | 286.9 | kanal | 1,438.1 | 5 |
| chan/mpsc1_unbounded | hio-chan | 30.2 | crossbeam | 39.4 | 1.3 |
| chan/mpsc16_b100 | hio-chan | 184 | crossfire | 213.2 | 1.2 |
| chan/mpsc16_unbounded | hio-chan | 18.1 | crossfire | 33.5 | 1.9 |
| chan/mpsc2_b100 | hio-chan | 136.1 | crossfire | 342.5 | 2.5 |
| chan/mpsc2_unbounded | hio-chan | 22.9 | kanal | 33.1 | 1.4 |
| chan/mpsc4_b100 | hio-chan | 189.1 | crossbeam | 133.5 | 0.7 |
| chan/mpsc4_unbounded | hio-chan | 10.2 | crossbeam | 31.2 | 3.1 |
| chan/mpsc8_b100 | hio-chan | 198.8 | crossfire | 211.3 | 1.1 |
| chan/mpsc8_unbounded | hio-chan | 12.9 | crossfire | 37.3 | 2.9 |
| chan/multiplex4 | hio-chan | 32.5 | crossfire | 972.7 | 30 |
| chan/oneshot_rt | hio-chan | 293.8 | crossfire | 283.8 | 1 |
| chan/rt_mpmc4_b100 | hio-chan | 31.2 | kanal | 40.3 | 1.3 |
| chan/rt_mpsc4_b100 | hio-chan | 26.5 | kanal | 40.2 | 1.5 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 27.1 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 24.8 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 245.7 | kanal | 99.2 | 0.4 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 1,925.6 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 35.4 | kanal | 77.4 | 2.2 |
| chan/rt_oneshot | hio-chan | 148.2 | tokio | 288 | 1.9 |
| chan/rt_select4_rr | hio-chan | 76.6 | kanal | 70.7 | 0.9 |
| chan/rt_select4_typed_rr | hio-chan | 81.2 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 24.5 | crossfire | 30.4 | 1.2 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 23.6 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 19.1 | - | - | - |
| chan/rt_spsc_park | hio-chan | 169.4 | kanal | 79.5 | 0.5 |
| chan/rt_spsc_park_asym | hio-chan-asym | 2,416.6 | - | - | - |
| chan/select4_bias | hio-chan | 410.1 | crossfire | 694.5 | 1.7 |
| chan/select4_rand | hio-chan | 200.7 | crossfire | 260.4 | 1.3 |
| chan/select4_rr | hio-chan | 173.5 | crossfire | 667.3 | 3.8 |
| chan/spsc_b100 | hio-chan | 1,653 | crossbeam | 642.6 | 0.4 |
| chan/spsc_one | hio-chan | 6,249.4 | kanal | 1,036.1 | 0.2 |
| chan/spsc_unbounded | hio-chan | 8.6 | kanal | 28.1 | 3.3 |
| chan/wg10k | hio-chan-inline | 54,942.4 | crossfire-inline | 57,528.9 | 1 |

#### Linux x86_64 · 4 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 27.6 | crossfire | 22.7 | 0.8 |
| chan/mpmc16_b100 | hio-chan | 53.2 | crossfire | 20.6 | 0.4 |
| chan/mpmc16_unbounded | hio-chan | 18.6 | kanal | 31.3 | 1.7 |
| chan/mpmc2_b100 | hio-chan | 41.8 | crossfire | 18.4 | 0.4 |
| chan/mpmc2_unbounded | hio-chan | 16.7 | crossfire | 17.8 | 1.1 |
| chan/mpmc4_b100 | hio-chan | 51 | crossfire | 25 | 0.5 |
| chan/mpmc4_unbounded | hio-chan | 16.8 | kanal | 23 | 1.4 |
| chan/mpmc8_b100 | hio-chan | 50.4 | crossfire | 20.7 | 0.4 |
| chan/mpmc8_unbounded | hio-chan | 18.4 | kanal | 26.5 | 1.4 |
| chan/mpsc1_b100 | hio-chan | 57 | crossbeam | 25.2 | 0.4 |
| chan/mpsc1_unbounded | hio-chan | 28.7 | crossfire | 19.1 | 0.7 |
| chan/mpsc16_b100 | hio-chan | 321.4 | crossbeam | 26.5 | 0.1 |
| chan/mpsc16_unbounded | hio-chan | 23 | kanal | 23.2 | 1 |
| chan/mpsc2_b100 | hio-chan | 65.1 | crossbeam | 23 | 0.4 |
| chan/mpsc2_unbounded | hio-chan | 64.3 | crossfire | 18.7 | 0.3 |
| chan/mpsc4_b100 | hio-chan | 77.7 | crossbeam | 25.8 | 0.3 |
| chan/mpsc4_unbounded | hio-chan | 25.2 | crossfire | 19.1 | 0.8 |
| chan/mpsc8_b100 | hio-chan | 204.9 | crossbeam | 27.2 | 0.1 |
| chan/mpsc8_unbounded | hio-chan | 23.6 | crossbeam | 19.9 | 0.8 |
| chan/multiplex4 | hio-chan | 26.8 | crossfire | 15.4 | 0.6 |
| chan/oneshot_rt | hio-chan | 294.2 | crossfire | 282.3 | 1 |
| chan/rt_mpmc4_b100 | hio-chan | 37.2 | kanal | 31.7 | 0.9 |
| chan/rt_mpsc4_b100 | hio-chan | 32.8 | crossfire | 27 | 0.8 |
| chan/rt_multiplex4 | hio-chan | 32.1 | tokio | 77.9 | 2.4 |
| chan/rt_oneshot | hio-chan | 174.9 | tokio | 284 | 1.6 |
| chan/rt_select4_rr | hio-chan | 67.5 | kanal | 77.3 | 1.1 |
| chan/rt_spsc_b100 | hio-chan | 28.8 | crossfire | 23.2 | 0.8 |
| chan/select4_bias | hio-chan | 91.5 | crossfire | 75.6 | 0.8 |
| chan/select4_rand | hio-chan | 142.3 | crossfire | 34.3 | 0.2 |
| chan/select4_rr | hio-chan | 155.2 | crossfire | 24.7 | 0.2 |
| chan/spsc_b100 | hio-chan | 16.2 | crossbeam | 26.2 | 1.6 |
| chan/spsc_one | hio-chan | 111.7 | kanal | 110.4 | 1 |
| chan/spsc_unbounded | hio-chan | 15.2 | kanal | 20.5 | 1.4 |
| chan/wg10k | hio-chan-inline | 52,400.2 | crossfire-inline | 55,482.8 | 1.1 |

#### Linux x86_64 · 8 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 26.1 | crossfire | 24.2 | 0.9 |
| chan/mpmc16_b100 | hio-chan | 284.5 | crossfire | 198.2 | 0.7 |
| chan/mpmc16_unbounded | hio-chan | 18.3 | kanal | 27.4 | 1.5 |
| chan/mpmc2_b100 | hio-chan | 186.2 | crossbeam | 129.7 | 0.7 |
| chan/mpmc2_unbounded | hio-chan | 78.2 | kanal | 21.7 | 0.3 |
| chan/mpmc4_b100 | hio-chan | 225.5 | crossfire | 154.5 | 0.7 |
| chan/mpmc4_unbounded | hio-chan | 43 | kanal | 24.6 | 0.6 |
| chan/mpmc8_b100 | hio-chan | 226.3 | kanal | 192.2 | 0.8 |
| chan/mpmc8_unbounded | hio-chan | 26.2 | kanal | 26.8 | 1 |
| chan/mpsc1_b100 | hio-chan | 37.8 | crossbeam | 36.9 | 1 |
| chan/mpsc1_unbounded | hio-chan | 30.8 | kanal | 20.4 | 0.7 |
| chan/mpsc16_b100 | hio-chan | 292.6 | crossfire | 206.4 | 0.7 |
| chan/mpsc16_unbounded | hio-chan | 7.2 | kanal | 23.7 | 3.3 |
| chan/mpsc2_b100 | hio-chan | 60.4 | crossbeam | 77 | 1.3 |
| chan/mpsc2_unbounded | hio-chan | 8 | kanal | 25.8 | 3.2 |
| chan/mpsc4_b100 | hio-chan | 133.8 | crossfire | 113.9 | 0.9 |
| chan/mpsc4_unbounded | hio-chan | 6.8 | kanal | 20.1 | 3 |
| chan/mpsc8_b100 | hio-chan | 258.7 | crossfire | 194.5 | 0.8 |
| chan/mpsc8_unbounded | hio-chan | 6.7 | kanal | 24.1 | 3.6 |
| chan/multiplex4 | hio-chan | 28.8 | crossfire | 26.4 | 0.9 |
| chan/oneshot_rt | hio-chan | 230.9 | crossfire | 219 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 32 | kanal | 29.9 | 0.9 |
| chan/rt_mpsc4_b100 | hio-chan | 25.8 | kanal | 28.9 | 1.1 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 26.1 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 17.2 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 178.4 | kanal | 78.5 | 0.4 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 709.4 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 27.7 | kanal | 43.4 | 1.6 |
| chan/rt_oneshot | hio-chan | 116.8 | tokio | 235.3 | 2 |
| chan/rt_select4_rr | hio-chan | 57.6 | kanal | 43.4 | 0.8 |
| chan/rt_select4_typed_rr | hio-chan | 59.5 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 20.3 | crossfire | 24.5 | 1.2 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 20.3 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 14.1 | - | - | - |
| chan/rt_spsc_park | hio-chan | 131.2 | kanal | 71.9 | 0.5 |
| chan/rt_spsc_park_asym | hio-chan-asym | 617.8 | - | - | - |
| chan/select4_bias | hio-chan | 126.6 | crossfire | 113.7 | 0.9 |
| chan/select4_rand | hio-chan | 224.6 | crossfire | 126.3 | 0.6 |
| chan/select4_rr | hio-chan | 255.1 | crossfire | 134.2 | 0.5 |
| chan/spsc_b100 | hio-chan | 67.3 | crossbeam | 55.4 | 0.8 |
| chan/spsc_one | hio-chan | 461.3 | crossfire | 341.8 | 0.7 |
| chan/spsc_unbounded | hio-chan | 16.8 | kanal | 20 | 1.2 |
| chan/wg10k | hio-chan-inline | 54,861.6 | crossfire-inline | 57,809.3 | 1.1 |

### Linux aarch64

#### Linux aarch64 · 6 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 36.4 | crossfire | 47.6 | 1.3 |
| chan/mpmc16_b100 | hio-chan | 116.2 | crossfire | 114.7 | 1 |
| chan/mpmc16_unbounded | hio-chan | 60.2 | crossfire | 44 | 0.7 |
| chan/mpmc2_b100 | hio-chan | 121.7 | crossfire | 175.6 | 1.4 |
| chan/mpmc2_unbounded | hio-chan | 50.7 | crossfire | 46.8 | 0.9 |
| chan/mpmc4_b100 | hio-chan | 106.8 | crossbeam | 186.8 | 1.7 |
| chan/mpmc4_unbounded | hio-chan | 32.9 | crossfire | 44 | 1.3 |
| chan/mpmc8_b100 | hio-chan | 113.5 | crossfire | 132.5 | 1.2 |
| chan/mpmc8_unbounded | hio-chan | 36.1 | crossfire | 43.5 | 1.2 |
| chan/mpsc1_b100 | hio-chan | 268.9 | crossbeam | 408.6 | 1.5 |
| chan/mpsc1_unbounded | hio-chan | 45.9 | kanal | 57.2 | 1.2 |
| chan/mpsc16_b100 | hio-chan | 108.3 | crossbeam | 335.9 | 3.1 |
| chan/mpsc16_unbounded | hio-chan | 13.7 | crossfire | 43.2 | 3.2 |
| chan/mpsc2_b100 | hio-chan | 304.1 | crossbeam | 246.8 | 0.8 |
| chan/mpsc2_unbounded | hio-chan | 32.9 | crossbeam | 51.9 | 1.6 |
| chan/mpsc4_b100 | hio-chan | 192.3 | crossbeam | 290.4 | 1.5 |
| chan/mpsc4_unbounded | hio-chan | 22.5 | crossfire | 45.4 | 2 |
| chan/mpsc8_b100 | hio-chan | 196.8 | crossbeam | 345.6 | 1.8 |
| chan/mpsc8_unbounded | hio-chan | 20.9 | crossfire | 44.1 | 2.1 |
| chan/multiplex4 | hio-chan | 118.1 | crossfire | 90.4 | 0.8 |
| chan/oneshot_rt | hio-chan | 322.1 | crossfire | 362.7 | 1.1 |
| chan/rt_mpmc4_b100 | hio-chan | 49.4 | kanal | 56.2 | 1.1 |
| chan/rt_mpsc4_b100 | hio-chan | 36.9 | kanal | 49.3 | 1.3 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 37.3 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 47 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 224 | kanal | 142.1 | 0.6 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 1,819.5 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 48.6 | kanal | 82.6 | 1.7 |
| chan/rt_oneshot | hio-chan | 183.2 | tokio | 385.3 | 2.1 |
| chan/rt_select4_rr | hio-chan | 69.4 | kanal | 78 | 1.1 |
| chan/rt_select4_typed_rr | hio-chan | 69.9 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 29 | crossfire | 40.5 | 1.4 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 28.6 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 31.5 | - | - | - |
| chan/rt_spsc_park | hio-chan | 156.5 | kanal | 120.5 | 0.8 |
| chan/rt_spsc_park_asym | hio-chan-asym | 1,811.9 | - | - | - |
| chan/select4_bias | hio-chan | 102 | crossfire | 338.9 | 3.3 |
| chan/select4_rand | hio-chan | 172 | crossfire | 177.8 | 1 |
| chan/select4_rr | hio-chan | 141.1 | crossfire | 175.3 | 1.2 |
| chan/spsc_b100 | hio-chan | 409.7 | std | 431.5 | 1.1 |
| chan/spsc_one | hio-chan | 1,863 | kanal | 2,542.1 | 1.4 |
| chan/spsc_unbounded | hio-chan | 39.5 | kanal | 63.4 | 1.6 |
| chan/wg10k | hio-chan-inline | 82,813.4 | crossfire-inline | 92,331.3 | 1.1 |

#### Linux aarch64 · 1 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 157.9 | crossfire | 183.7 | 1.2 |
| chan/mpmc16_b100 | hio-chan | 4,974 | flume | 2,696.3 | 0.5 |
| chan/mpmc16_unbounded | hio-chan | 231.4 | flume | 155.9 | 0.7 |
| chan/mpmc2_b100 | hio-chan | 380.4 | kanal | 356.8 | 0.9 |
| chan/mpmc2_unbounded | hio-chan | 245.8 | flume | 182.8 | 0.7 |
| chan/mpmc4_b100 | hio-chan | 438.6 | kanal | 394.7 | 0.9 |
| chan/mpmc4_unbounded | hio-chan | 244.7 | flume | 158.8 | 0.6 |
| chan/mpmc8_b100 | hio-chan | 1,165 | crossfire | 518.9 | 0.4 |
| chan/mpmc8_unbounded | hio-chan | 858.2 | flume | 152.6 | 0.2 |
| chan/mpsc1_b100 | hio-chan | 301.2 | kanal | 299.7 | 1 |
| chan/mpsc1_unbounded | hio-chan | 165.1 | kanal | 155.2 | 0.9 |
| chan/mpsc16_b100 | hio-chan | 129,000.8 | kanal | 45,343.3 | 0.4 |
| chan/mpsc16_unbounded | hio-chan | 180 | kanal | 143.6 | 0.8 |
| chan/mpsc2_b100 | hio-chan | 561.8 | kanal | 630.5 | 1.1 |
| chan/mpsc2_unbounded | hio-chan | 171.8 | kanal | 180.6 | 1.1 |
| chan/mpsc4_b100 | hio-chan | 1,856.7 | kanal | 1,358.3 | 0.7 |
| chan/mpsc4_unbounded | hio-chan | 166.7 | kanal | 138.9 | 0.8 |
| chan/mpsc8_b100 | hio-chan | 13,126 | kanal | 10,861.8 | 0.8 |
| chan/mpsc8_unbounded | hio-chan | 162.3 | kanal | 135.1 | 0.8 |
| chan/multiplex4 | hio-chan | 1,558.8 | crossfire | 2,494.2 | 1.6 |
| chan/oneshot_rt | hio-chan | 1,944.5 | crossfire | 1,856.2 | 1 |
| chan/rt_mpmc4_b100 | hio-chan | 238.3 | kanal | 277.6 | 1.2 |
| chan/rt_mpsc4_b100 | hio-chan | 204.1 | crossfire | 268 | 1.3 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 198.4 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 203.3 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 1,508.5 | kanal | 754.8 | 0.5 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 1,560.5 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 229.4 | kanal | 484.2 | 2.1 |
| chan/rt_oneshot | hio-chan | 919.6 | tokio | 2,066.2 | 2.2 |
| chan/rt_select4_rr | hio-chan | 446 | kanal | 471 | 1.1 |
| chan/rt_select4_typed_rr | hio-chan | 449.4 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 144.3 | crossfire | 187.3 | 1.3 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 143 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 142.2 | - | - | - |
| chan/rt_spsc_park | hio-chan | 1,134.1 | kanal | 678.4 | 0.6 |
| chan/rt_spsc_park_asym | hio-chan-asym | 1,195.4 | - | - | - |
| chan/select4_bias | hio-chan | 2,417.5 | crossfire | 1,379.5 | 0.6 |
| chan/select4_rand | hio-chan | 2,311 | crossfire | 3,695 | 1.6 |
| chan/select4_rr | hio-chan | 1,580.2 | crossfire | 2,729.4 | 1.7 |
| chan/spsc_b100 | hio-chan | 230.5 | crossfire | 244.6 | 1.1 |
| chan/spsc_one | hio-chan | 15,624.3 | kanal | 4,857.9 | 0.3 |
| chan/spsc_unbounded | hio-chan | 91 | kanal | 153 | 1.7 |
| chan/wg10k | hio-chan-inline | 246,201 | crossfire-inline | 302,377.6 | 1.2 |

### macOS aarch64

#### macOS aarch64 · 12 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 16.4 | crossfire | 14 | 0.8 |
| chan/mpmc16_b100 | hio-chan | 72.9 | crossbeam | 41 | 0.6 |
| chan/mpmc16_unbounded | hio-chan | 35.9 | crossbeam | 19.4 | 0.5 |
| chan/mpmc2_b100 | hio-chan | 24.8 | crossbeam | 26.2 | 1.1 |
| chan/mpmc2_unbounded | hio-chan | 15.2 | crossbeam | 10.1 | 0.7 |
| chan/mpmc4_b100 | hio-chan | 40.7 | crossbeam | 67.8 | 1.7 |
| chan/mpmc4_unbounded | hio-chan | 17.4 | crossbeam | 12.7 | 0.7 |
| chan/mpmc8_b100 | hio-chan | 62.7 | crossbeam | 39.9 | 0.6 |
| chan/mpmc8_unbounded | hio-chan | 21.6 | crossbeam | 17 | 0.8 |
| chan/mpsc1_b100 | hio-chan | 44.7 | crossbeam | 27 | 0.6 |
| chan/mpsc1_unbounded | hio-chan | 13.4 | crossfire | 9 | 0.7 |
| chan/mpsc16_b100 | hio-chan | 86.4 | crossbeam | 87.7 | 1 |
| chan/mpsc16_unbounded | hio-chan | 76.7 | crossfire | 24.7 | 0.3 |
| chan/mpsc2_b100 | hio-chan | 51.7 | crossbeam | 39.6 | 0.8 |
| chan/mpsc2_unbounded | hio-chan | 37.6 | crossbeam | 9.9 | 0.3 |
| chan/mpsc4_b100 | hio-chan | 84.7 | crossbeam | 76.7 | 0.9 |
| chan/mpsc4_unbounded | hio-chan | 37.9 | kanal | 10.7 | 0.3 |
| chan/mpsc8_b100 | hio-chan | 106.6 | crossbeam | 120.1 | 1.1 |
| chan/mpsc8_unbounded | hio-chan | 62.7 | kanal | 24.3 | 0.4 |
| chan/multiplex4 | hio-chan | 12.3 | crossfire | 6.9 | 0.6 |
| chan/oneshot_rt | hio-chan | 584 | tokio | 575.9 | 1 |
| chan/rt_mpmc4_b100 | hio-chan | 17.4 | kanal | 33.7 | 1.9 |
| chan/rt_mpsc4_b100 | hio-chan | 14 | crossfire | 21.6 | 1.5 |
| chan/rt_multiplex4 | hio-chan | 17.5 | kanal | 30.1 | 1.7 |
| chan/rt_oneshot | hio-chan | 71.6 | tokio | 567.9 | 7.9 |
| chan/rt_select4_rr | hio-chan | 32.2 | kanal | 30.3 | 0.9 |
| chan/rt_spsc_b100 | hio-chan | 10.7 | crossfire | 13.8 | 1.3 |
| chan/select4_bias | hio-chan | 38.5 | crossfire | 39.7 | 1 |
| chan/select4_rand | hio-chan | 135.6 | crossfire | 37.6 | 0.3 |
| chan/select4_rr | hio-chan | 67 | crossfire | 52.8 | 0.8 |
| chan/spsc_b100 | hio-chan | 16.1 | crossfire | 12.5 | 0.8 |
| chan/spsc_one | hio-chan | 69.1 | crossfire | 98 | 1.4 |
| chan/spsc_unbounded | hio-chan | 7.6 | crossbeam | 9.2 | 1.2 |
| chan/wg10k | hio-chan-inline | 36,190.3 | crossfire-inline | 35,673.5 | 1 |

#### macOS aarch64 · 12 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 12.9 | crossfire | 14.3 | 1.1 |
| chan/mpmc16_b100 | hio-chan | 46.3 | crossbeam | 45.9 | 1 |
| chan/mpmc16_unbounded | hio-chan | 11 | crossbeam | 19.4 | 1.8 |
| chan/mpmc2_b100 | hio-chan | 21.8 | crossbeam | 39.7 | 1.8 |
| chan/mpmc2_unbounded | hio-chan | 19.3 | crossbeam | 15.7 | 0.8 |
| chan/mpmc4_b100 | hio-chan | 30.4 | crossbeam | 39.4 | 1.3 |
| chan/mpmc4_unbounded | hio-chan | 11.3 | crossfire | 13.7 | 1.2 |
| chan/mpmc8_b100 | hio-chan | 41.3 | crossbeam | 45.2 | 1.1 |
| chan/mpmc8_unbounded | hio-chan | 13.9 | crossbeam | 17.9 | 1.3 |
| chan/mpsc1_b100 | hio-chan | 19.4 | crossfire | 53.8 | 2.8 |
| chan/mpsc1_unbounded | hio-chan | 11.3 | crossfire | 9.9 | 0.9 |
| chan/mpsc16_b100 | hio-chan | 54.7 | crossbeam | 83.9 | 1.5 |
| chan/mpsc16_unbounded | hio-chan | 4.6 | kanal | 12.3 | 2.7 |
| chan/mpsc2_b100 | hio-chan | 22.4 | crossbeam | 38.3 | 1.7 |
| chan/mpsc2_unbounded | hio-chan | 4.4 | kanal | 10.9 | 2.5 |
| chan/mpsc4_b100 | hio-chan | 26.2 | crossbeam | 43.1 | 1.6 |
| chan/mpsc4_unbounded | hio-chan | 3.7 | kanal | 11 | 2.9 |
| chan/mpsc8_b100 | hio-chan | 39.5 | crossbeam | 46.5 | 1.2 |
| chan/mpsc8_unbounded | hio-chan | 5 | kanal | 11.6 | 2.3 |
| chan/multiplex4 | hio-chan | 24.3 | crossfire | 9.2 | 0.4 |
| chan/oneshot_rt | hio-chan | 576.1 | tokio | 587.9 | 1 |
| chan/rt_mpmc4_b100 | hio-chan | 15.8 | kanal | 34.2 | 2.2 |
| chan/rt_mpsc4_b100 | hio-chan | 12.2 | crossfire | 24.2 | 2 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 12.2 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 12.1 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 70.4 | kanal | 221.9 | 3.2 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 70.4 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 10.3 | kanal | 33.6 | 3.3 |
| chan/rt_oneshot | hio-chan | 58.9 | tokio | 584.7 | 9.9 |
| chan/rt_select4_rr | hio-chan | 22.2 | kanal | 33.4 | 1.5 |
| chan/rt_select4_typed_rr | hio-chan | 23 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 8.1 | crossfire | 14.2 | 1.7 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 7.8 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 7.8 | - | - | - |
| chan/rt_spsc_park | hio-chan | 66.5 | kanal | 193.1 | 2.9 |
| chan/rt_spsc_park_asym | hio-chan-asym | 67.4 | - | - | - |
| chan/select4_bias | hio-chan | 32.8 | crossfire | 53.5 | 1.6 |
| chan/select4_rand | hio-chan | 55 | crossfire | 47.7 | 0.9 |
| chan/select4_rr | hio-chan | 54.5 | crossfire | 46.6 | 0.9 |
| chan/spsc_b100 | hio-chan | 7.4 | crossfire | 16.4 | 2.2 |
| chan/spsc_one | hio-chan | 98.4 | crossfire | 127.7 | 1.3 |
| chan/spsc_unbounded | hio-chan | 10.6 | std | 10.8 | 1 |
| chan/wg10k | hio-chan-inline | 40,209.6 | crossfire-inline | 39,467.7 | 1 |

### Windows x86_64

#### Windows x86_64 · 8 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 24.2 | crossfire | 31.4 | 1.3 |
| chan/mpmc16_b100 | hio-chan | 33.2 | crossfire | 33.4 | 1 |
| chan/mpmc16_unbounded | hio-chan | 14.8 | crossbeam | 34.8 | 2.3 |
| chan/mpmc2_b100 | hio-chan | 32.6 | crossfire | 25 | 0.8 |
| chan/mpmc2_unbounded | hio-chan | 28.1 | kanal | 24.2 | 0.9 |
| chan/mpmc4_b100 | hio-chan | 35.3 | crossfire | 30.5 | 0.9 |
| chan/mpmc4_unbounded | hio-chan | 16.8 | kanal | 27.9 | 1.7 |
| chan/mpmc8_b100 | hio-chan | 33 | crossfire | 32.6 | 1 |
| chan/mpmc8_unbounded | hio-chan | 17.9 | crossbeam | 35 | 2 |
| chan/mpsc1_b100 | hio-chan | 34.8 | crossfire | 17.1 | 0.5 |
| chan/mpsc1_unbounded | hio-chan | 28.7 | crossbeam | 29 | 1 |
| chan/mpsc16_b100 | hio-chan | 41.2 | crossbeam | 50.1 | 1.2 |
| chan/mpsc16_unbounded | hio-chan | 13.3 | kanal | 29 | 2.2 |
| chan/mpsc2_b100 | hio-chan | 36 | crossfire | 19.7 | 0.5 |
| chan/mpsc2_unbounded | hio-chan | 12.3 | kanal | 26.7 | 2.2 |
| chan/mpsc4_b100 | hio-chan | 43.2 | crossfire | 33.5 | 0.8 |
| chan/mpsc4_unbounded | hio-chan | 9.8 | kanal | 25 | 2.6 |
| chan/mpsc8_b100 | hio-chan | 42.4 | crossbeam | 42 | 1 |
| chan/mpsc8_unbounded | hio-chan | 12.2 | kanal | 26.2 | 2.1 |
| chan/multiplex4 | hio-chan | 21.3 | crossfire | 21.3 | 1 |
| chan/oneshot_rt | hio-chan | 404.1 | crossfire | 383.7 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 37.3 | kanal | 40.2 | 1.1 |
| chan/rt_mpsc4_b100 | hio-chan | 34.1 | kanal | 35.1 | 1 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 31.3 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 21.5 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 169 | kanal | 123.7 | 0.7 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 471.4 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 32.3 | kanal | 96.5 | 3 |
| chan/rt_oneshot | hio-chan | 172.5 | tokio | 444.3 | 2.6 |
| chan/rt_select4_rr | hio-chan | 71.5 | kanal | 96.7 | 1.4 |
| chan/rt_select4_typed_rr | hio-chan | 66.1 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 24.9 | crossfire | 32.5 | 1.3 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 21.9 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 17.9 | - | - | - |
| chan/rt_spsc_park | hio-chan | 123.3 | kanal | 103.4 | 0.8 |
| chan/rt_spsc_park_asym | hio-chan-asym | 444.7 | - | - | - |
| chan/select4_bias | hio-chan | 58.7 | crossfire | 60.3 | 1 |
| chan/select4_rand | hio-chan | 88.7 | crossfire | 58.2 | 0.7 |
| chan/select4_rr | hio-chan | 73.2 | crossfire | 64 | 0.9 |
| chan/spsc_b100 | hio-chan | 22.9 | crossfire | 19.6 | 0.9 |
| chan/spsc_one | hio-chan | 109 | kanal | 108.6 | 1 |
| chan/spsc_unbounded | hio-chan | 3.6 | kanal | 26.6 | 7.4 |
| chan/wg10k | hio-chan-inline | 64,429.9 | crossfire-inline | 95,671.9 | 1.5 |

### Windows aarch64

#### Windows aarch64 · 8 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 98.6 | crossfire | 132.4 | 1.3 |
| chan/mpmc16_b100 | hio-chan | 73.8 | crossbeam | 101.1 | 1.4 |
| chan/mpmc16_unbounded | hio-chan | 70.9 | crossbeam | 93.6 | 1.3 |
| chan/mpmc2_b100 | hio-chan | 65.6 | crossfire | 78 | 1.2 |
| chan/mpmc2_unbounded | hio-chan | 89.9 | crossfire | 81 | 0.9 |
| chan/mpmc4_b100 | hio-chan | 70.7 | crossfire | 77.4 | 1.1 |
| chan/mpmc4_unbounded | hio-chan | 76.4 | crossbeam | 91.7 | 1.2 |
| chan/mpmc8_b100 | hio-chan | 73 | crossfire | 76.2 | 1 |
| chan/mpmc8_unbounded | hio-chan | 73.7 | crossbeam | 93.6 | 1.3 |
| chan/mpsc1_b100 | hio-chan | 104.9 | std | 91.6 | 0.9 |
| chan/mpsc1_unbounded | hio-chan | 80.3 | crossfire | 83.5 | 1 |
| chan/mpsc16_b100 | hio-chan | 120.3 | crossbeam | 120.8 | 1 |
| chan/mpsc16_unbounded | hio-chan | 72.8 | crossbeam | 94.1 | 1.3 |
| chan/mpsc2_b100 | hio-chan | 112 | crossbeam | 114.3 | 1 |
| chan/mpsc2_unbounded | hio-chan | 41.4 | crossfire | 84.1 | 2 |
| chan/mpsc4_b100 | hio-chan | 116.3 | crossbeam | 107.7 | 0.9 |
| chan/mpsc4_unbounded | hio-chan | 73.5 | crossbeam | 90.6 | 1.2 |
| chan/mpsc8_b100 | hio-chan | 117.1 | crossbeam | 109.2 | 0.9 |
| chan/mpsc8_unbounded | hio-chan | 73.2 | crossbeam | 94.9 | 1.3 |
| chan/multiplex4 | hio-chan | 60.6 | crossfire | 47.7 | 0.8 |
| chan/oneshot_rt | hio-chan | 2,390.5 | crossfire | 2,339.4 | 1 |
| chan/rt_mpmc4_b100 | hio-chan | 129.5 | kanal | 175 | 1.4 |
| chan/rt_mpsc4_b100 | hio-chan | 119.8 | kanal | 167 | 1.4 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 123.9 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 121.1 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 941.3 | kanal | 547.1 | 0.6 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 3,394.2 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 133.5 | tokio | 476.5 | 3.6 |
| chan/rt_oneshot | hio-chan | 1,009.5 | tokio | 2,427.9 | 2.4 |
| chan/rt_select4_rr | hio-chan | 258.7 | tokio | 478.4 | 1.8 |
| chan/rt_select4_typed_rr | hio-chan | 262.1 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 88.6 | crossfire | 132.4 | 1.5 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 92.6 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 90.2 | - | - | - |
| chan/rt_spsc_park | hio-chan | 702.6 | kanal | 482.1 | 0.7 |
| chan/rt_spsc_park_asym | hio-chan-asym | 3,177.3 | - | - | - |
| chan/select4_bias | hio-chan | 149.3 | crossfire | 122.3 | 0.8 |
| chan/select4_rand | hio-chan | 144.2 | crossfire | 112.9 | 0.8 |
| chan/select4_rr | hio-chan | 135.1 | crossfire | 97 | 0.7 |
| chan/spsc_b100 | hio-chan | 38.9 | std | 91.3 | 2.3 |
| chan/spsc_one | hio-chan | 164.9 | crossbeam | 274.7 | 1.7 |
| chan/spsc_unbounded | hio-chan | 51.7 | crossfire | 73.2 | 1.4 |
| chan/wg10k | hio-chan-inline | 155,955.4 | crossfire-inline | 201,757.4 | 1.3 |
