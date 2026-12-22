### Linux x86_64

#### Linux x86_64 · 4 jezgre

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 67.9 | vec | 64.8 | 1 |
| buf/alloc_free_4k | hio-local | 77.3 | bytes | 75.4 | 1 |
| buf/alloc_free_64b | hio-local | 9.5 | vec | 9.6 | 1 |
| buf/alloc_free_64k | hio-local | 66.6 | bytes | 65.7 | 1 |
| buf/clone_handle | hio-local | 4.8 | bytes | 27.5 | 5.7 |
| buf/fill | hio-local | 39.9 | vec | 37.3 | 0.9 |
| buf/pool_1m | hio-pool | 2.5 | - | - | - |
| buf/pool_4k | hio-pool | 31.7 | - | - | - |
| buf/pool_64b | hio-pool | 31.1 | - | - | - |
| buf/pool_64k | hio-pool | 35 | - | - | - |
| buf/split_view | hio-local | 4.1 | bytes | 28.7 | 7 |

#### Linux x86_64 · 8 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 31.6 | vec | 36.3 | 1.1 |
| buf/alloc_free_4k | hio-local | 39.1 | vec | 40.4 | 1 |
| buf/alloc_free_64b | hio-local | 9 | vec | 9.1 | 1 |
| buf/alloc_free_64k | hio-local | 32.2 | vec | 36.9 | 1.1 |
| buf/clone_handle | hio-local | 5.4 | bytes | 23.7 | 4.4 |
| buf/fill | hio-local | 50.7 | bytes | 46.6 | 0.9 |
| buf/pool_1m | hio-pool | 2.4 | - | - | - |
| buf/pool_4k | hio-pool | 32.8 | - | - | - |
| buf/pool_64b | hio-pool | 31.6 | - | - | - |
| buf/pool_64k | hio-pool | 33.2 | - | - | - |
| buf/split_view | hio-local | 5.3 | bytes | 23.1 | 4.4 |

#### Linux x86_64 · 8 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 46 | vec | 43.1 | 0.9 |
| buf/alloc_free_4k | hio-local | 55.7 | vec | 57.6 | 1 |
| buf/alloc_free_64b | hio-local | 12.2 | vec | 13.7 | 1.1 |
| buf/alloc_free_64k | hio-local | 66.6 | bytes | 61.2 | 0.9 |
| buf/clone_handle | hio-local | 6.4 | bytes | 26.2 | 4.1 |
| buf/fill | hio-local | 69 | bytes | 66.5 | 1 |
| buf/pool_1m | hio-pool | 2.6 | - | - | - |
| buf/pool_4k | hio-pool | 31.9 | - | - | - |
| buf/pool_64b | hio-pool | 34.2 | - | - | - |
| buf/pool_64k | hio-pool | 39.3 | - | - | - |
| buf/split_view | hio-local | 6.1 | bytes | 25.4 | 4.2 |

#### Linux x86_64 · 4 jezgre

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 5,345.2 | bytes | 5,049.7 | 0.9 |
| buf/alloc_free_4k | hio-local | 48.4 | vec | 48.7 | 1 |
| buf/alloc_free_64b | hio-local | 43.4 | vec | 43.3 | 1 |
| buf/alloc_free_64k | hio-aligned | 5,956.6 | vec | 5,871.4 | 1 |
| buf/clone_handle | hio-local | 5.1 | bytes | 19.9 | 3.9 |
| buf/fill | hio-local | 60.8 | vec | 64.5 | 1.1 |
| buf/pool_1m | hio-pool | 2.7 | - | - | - |
| buf/pool_4k | hio-pool | 30.6 | - | - | - |
| buf/pool_64b | hio-pool | 30.1 | - | - | - |
| buf/pool_64k | hio-pool | 32 | - | - | - |
| buf/split_view | hio-local | 5 | bytes | 22 | 4.4 |

#### Linux x86_64 · 8 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 31.8 | vec | 30.7 | 1 |
| buf/alloc_free_4k | hio-local | 39.8 | vec | 37.2 | 0.9 |
| buf/alloc_free_64b | hio-local | 12.3 | vec | 9.1 | 0.7 |
| buf/alloc_free_64k | hio-local | 33.6 | vec | 32.1 | 1 |
| buf/clone_handle | hio-local | 5.5 | bytes | 20.9 | 3.8 |
| buf/fill | hio-local | 45.5 | vec | 47.1 | 1 |
| buf/pool_1m | hio-pool | 2.8 | - | - | - |
| buf/pool_4k | hio-pool | 36.2 | - | - | - |
| buf/pool_64b | hio-pool | 33.2 | - | - | - |
| buf/pool_64k | hio-pool | 37.7 | - | - | - |
| buf/split_view | hio-local | 5.6 | bytes | 23.1 | 4.2 |

### Linux aarch64

#### Linux aarch64 · 6 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 58.2 | vec | 57.9 | 1 |
| buf/alloc_free_4k | hio-local | 51.4 | vec | 51.3 | 1 |
| buf/alloc_free_64b | hio-local | 18.8 | vec | 16.9 | 0.9 |
| buf/alloc_free_64k | hio-local | 85.3 | vec | 63.6 | 0.7 |
| buf/clone_handle | hio-local | 4.1 | bytes | 26.2 | 6.3 |
| buf/fill | hio-local | 143 | vec | 105.8 | 0.7 |
| buf/pool_1m | hio-pool | 3.7 | - | - | - |
| buf/pool_4k | hio-pool | 27.3 | - | - | - |
| buf/pool_64b | hio-pool | 26.3 | - | - | - |
| buf/pool_64k | hio-pool | 51.3 | - | - | - |
| buf/split_view | hio-local | 4.4 | bytes | 21.9 | 5 |

#### Linux aarch64 · 1 jezgra

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 387.5 | vec | 387 | 1 |
| buf/alloc_free_4k | hio-local | 496.6 | vec | 492.6 | 1 |
| buf/alloc_free_64b | hio-local | 103 | vec | 97.4 | 0.9 |
| buf/alloc_free_64k | hio-local | 404.4 | vec | 400.1 | 1 |
| buf/clone_handle | hio-local | 20.8 | bytes | 82 | 3.9 |
| buf/fill | hio-local | 328.6 | vec | 323.8 | 1 |
| buf/pool_1m | hio-pool | 16.9 | - | - | - |
| buf/pool_4k | hio-pool | 129.2 | - | - | - |
| buf/pool_64b | hio-pool | 124.1 | - | - | - |
| buf/pool_64k | hio-pool | 127.3 | - | - | - |
| buf/split_view | hio-local | 17.7 | bytes | 90 | 5.1 |

### macOS aarch64

#### macOS aarch64 · 12 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 97.1 | vec | 95.1 | 1 |
| buf/alloc_free_4k | hio-local | 15 | vec | 14.8 | 1 |
| buf/alloc_free_64b | hio-local | 10.1 | vec | 9.7 | 1 |
| buf/alloc_free_64k | hio-aligned | 94.3 | vec | 94.1 | 1 |
| buf/clone_handle | hio-local | 3.8 | bytes | 3.9 | 1 |
| buf/fill | hio-local | 37 | bytes | 36.4 | 1 |
| buf/pool_1m | hio-pool | 1.7 | - | - | - |
| buf/pool_4k | hio-pool | 10 | - | - | - |
| buf/pool_64b | hio-pool | 10 | - | - | - |
| buf/pool_64k | hio-pool | 10 | - | - | - |
| buf/split_view | hio-local | 3.8 | bytes | 4.7 | 1.2 |

#### macOS aarch64 · 12 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-aligned | 106 | vec | 106.1 | 1 |
| buf/alloc_free_4k | hio-local | 16.2 | vec | 16.3 | 1 |
| buf/alloc_free_64b | hio-local | 10.9 | bytes | 11.3 | 1 |
| buf/alloc_free_64k | hio-aligned | 105.1 | vec | 105.2 | 1 |
| buf/clone_handle | hio-local | 4.1 | bytes | 4.1 | 1 |
| buf/fill | hio-local | 40.3 | vec | 40.2 | 1 |
| buf/pool_1m | hio-pool | 1.8 | - | - | - |
| buf/pool_4k | hio-pool | 12.9 | - | - | - |
| buf/pool_64b | hio-pool | 12.8 | - | - | - |
| buf/pool_64k | hio-pool | 13.1 | - | - | - |
| buf/split_view | hio-local | 4 | bytes | 5.4 | 1.3 |

### Windows x86_64

#### Windows x86_64 · 8 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 8,135.3 | bytes | 8,271.3 | 1 |
| buf/alloc_free_4k | hio-local | 50.6 | vec | 50.4 | 1 |
| buf/alloc_free_64b | hio-aligned | 49.6 | bytes | 57.7 | 1.2 |
| buf/alloc_free_64k | hio-aligned | 227.4 | vec | 212.7 | 0.9 |
| buf/clone_handle | hio-local | 3.7 | bytes | 21.6 | 5.8 |
| buf/fill | hio-local | 39.4 | bytes | 39.8 | 1 |
| buf/pool_1m | hio-pool | 2.4 | - | - | - |
| buf/pool_4k | hio-pool | 24.6 | - | - | - |
| buf/pool_64b | hio-pool | 23 | - | - | - |
| buf/pool_64k | hio-pool | 28 | - | - | - |
| buf/split_view | hio-local | 2.9 | bytes | 20.8 | 7.2 |

### Windows aarch64

#### Windows aarch64 · 8 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 1,119.6 | vec | 1,139.1 | 1 |
| buf/alloc_free_4k | hio-local | 537.1 | vec | 527.4 | 1 |
| buf/alloc_free_64b | hio-local | 454.3 | vec | 449.3 | 1 |
| buf/alloc_free_64k | hio-local | 2,892.7 | vec | 2,877.9 | 1 |
| buf/clone_handle | hio-local | 12.7 | bytes | 50.1 | 3.9 |
| buf/fill | hio-local | 202.9 | vec | 197.4 | 1 |
| buf/pool_1m | hio-pool | 9.8 | - | - | - |
| buf/pool_4k | hio-pool | 77.8 | - | - | - |
| buf/pool_64b | hio-pool | 76.2 | - | - | - |
| buf/pool_64k | hio-pool | 78.9 | - | - | - |
| buf/split_view | hio-local | 10.9 | bytes | 56.6 | 5.2 |
