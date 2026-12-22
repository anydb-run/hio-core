### Linux x86_64

#### Linux x86_64 · 4 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 303,581.4 | tokio | 983,050.3 | 3.2 |
| spawn/blocking_round | hio | 25,422.9 | tokio | 41,565.7 | 1.6 |
| spawn/done | hio | 58.1 | tokio-ct | 296 | 5.1 |
| spawn/many_batch | hio | 2,858.1 | monoio | 8,345.8 | 2.9 |
| spawn/remote_wake | hio-mesh | 44,838.7 | - | - | - |
| spawn/yield_rt | hio | 21.9 | tokio-mt | 59.8 | 2.7 |
| timer/arm_cancel | hio | 51.1 | compio | 102.6 | 2 |
| timer/fire_batch | - | - | compio | 73,860.6 | - |
| timer/fire_batch_virtual | hio | 58,741.1 | tokio-ct | 1,100,106.6 | 18.7 |
| timer/fire_sub_tick | hio | 673,124.9 | smol | 533,429.3 | 0.8 |
| timer/timeout_ready | hio | 4.9 | compio | 5.5 | 1.1 |

#### Linux x86_64 · 8 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 156,571.3 | tokio | 412,115.1 | 2.6 |
| spawn/blocking_round | hio | 20,384.5 | tokio | 31,123.5 | 1.5 |
| spawn/done | hio | 85.2 | monoio | 145.1 | 1.7 |
| spawn/many_batch | hio | 5,519.3 | monoio | 4,079 | 0.7 |
| spawn/remote_wake | hio-mesh | 39,102.2 | - | - | - |
| spawn/yield_rt | hio | 27.7 | tokio-mt | 34.4 | 1.2 |
| timer/arm_cancel | hio | 31.2 | compio | 108 | 3.5 |
| timer/fire_batch | - | - | smol | 77,943 | - |
| timer/fire_batch_virtual | hio | 81,308.9 | tokio-ct | 418,299.8 | 5.1 |
| timer/timeout_ready | hio | 11.3 | compio | 5.8 | 0.5 |

#### Linux x86_64 · 8 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 454,629.2 | tokio | 1,863,651.1 | 4.1 |
| spawn/blocking_round | hio | 199,413.3 | tokio | 531,214.1 | 2.7 |
| spawn/done | hio | 100.7 | monoio | 210.1 | 2.1 |
| spawn/many_batch | hio | 3,871.5 | monoio | 5,850.7 | 1.5 |
| spawn/remote_wake | hio-mesh | 683,825.6 | - | - | - |
| spawn/yield_rt | hio | 37.6 | tokio-mt | 44 | 1.2 |
| timer/arm_cancel | hio | 63.1 | compio | 162.3 | 2.6 |
| timer/fire_batch | - | - | smol | 278,563.5 | - |
| timer/fire_batch_virtual | hio | 62,390 | tokio-ct | 494,174.8 | 7.9 |
| timer/fire_sub_tick | hio | 789,482.7 | tokio-ct | 234,619.2 | 0.3 |
| timer/timeout_ready | hio | 6.1 | compio | 7.3 | 1.2 |

#### Linux x86_64 · 4 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 97,194.6 | tokio | 507,787.1 | 5.2 |
| spawn/blocking_round | hio | 21,113 | tokio | 26,168.1 | 1.2 |
| spawn/done | hio | 73.8 | monoio | 165.1 | 2.2 |
| spawn/many_batch | hio | 4,931.1 | monoio | 4,124.7 | 0.8 |
| spawn/remote_wake | hio-mesh | 17,697.1 | - | - | - |
| spawn/yield_rt | hio | 22.3 | tokio-mt | 33 | 1.5 |
| timer/arm_cancel | hio | 26.3 | compio | 112.5 | 4.3 |
| timer/fire_batch | - | - | compio | 65,634.2 | - |
| timer/fire_batch_virtual | hio | 94,095.5 | tokio-ct | 696,041.5 | 7.4 |
| timer/timeout_ready | hio | 10.1 | compio | 5.2 | 0.5 |

#### Linux x86_64 · 8 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 152,159.5 | tokio | 546,116.2 | 3.6 |
| spawn/blocking_round | hio | 23,228.3 | tokio | 28,905.5 | 1.2 |
| spawn/done | hio | 62.1 | monoio | 147.8 | 2.4 |
| spawn/many_batch | hio | 2,793.9 | monoio | 4,422.9 | 1.6 |
| spawn/remote_wake | hio-mesh | 41,107.4 | - | - | - |
| spawn/yield_rt | hio | 22.8 | tokio-mt | 34.6 | 1.5 |
| timer/arm_cancel | hio | 26.9 | compio | 109.4 | 4.1 |
| timer/fire_batch | - | - | compio | 73,867.9 | - |
| timer/fire_batch_virtual | hio | 36,425.6 | tokio-ct | 356,562.4 | 9.8 |
| timer/timeout_ready | hio | 5.4 | compio | 5.6 | 1 |

### Linux aarch64

#### Linux aarch64 · 6 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 339,951.2 | tokio | 4,430,512.5 | 13 |
| spawn/blocking_round | hio | 66,008.4 | tokio | 177,118.6 | 2.7 |
| spawn/done | hio | 66.6 | monoio | 318.8 | 4.8 |
| spawn/many_batch | hio | 3,793.2 | monoio | 5,493.9 | 1.4 |
| spawn/remote_wake | hio-mesh | 172,618.4 | - | - | - |
| spawn/yield_rt | hio | 35 | tokio-mt | 61.6 | 1.8 |
| timer/arm_cancel | hio | 54.3 | compio | 111.5 | 2.1 |
| timer/fire_batch | - | - | compio | 85,347 | - |
| timer/fire_batch_virtual | hio | 65,511.9 | tokio-ct | 679,584.8 | 10.4 |
| timer/fire_sub_tick | hio | 900,565.2 | tokio-ct | 338,559.3 | 0.4 |
| timer/timeout_ready | hio | 6.7 | compio | 5.4 | 0.8 |

#### Linux aarch64 · 1 цөм

Үйл явдлын реактор: epoll. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 5,120,958.4 | tokio | 4,770,604.7 | 0.9 |
| spawn/blocking_round | hio | 80,512.7 | tokio | 68,638.3 | 0.9 |
| spawn/done | hio | 521.7 | tokio-ct | 1,756.3 | 3.4 |
| spawn/many_batch | hio | 21,102.8 | smol | 98,337.4 | 4.7 |
| spawn/remote_wake | hio-mesh | 77,123.5 | - | - | - |
| spawn/yield_rt | hio | 205.3 | tokio-mt | 340.5 | 1.7 |
| timer/arm_cancel | hio | 324 | tokio-mt | 1,544.4 | 4.8 |
| timer/fire_batch | - | - | smol | 186,300 | - |
| timer/fire_batch_virtual | hio | 394,372.1 | tokio-ct | 4,007,198.4 | 10.2 |
| timer/fire_sub_tick | hio | 5,065,765.6 | smol | 1,218,508.3 | 0.2 |
| timer/timeout_ready | hio | 21.6 | tokio-ct | 391.9 | 18.1 |

### macOS aarch64

#### macOS aarch64 · 12 цөм

Үйл явдлын реактор: kqueue. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 131,650.6 | tokio | 475,593 | 3.6 |
| spawn/blocking_round | hio | 3,449 | tokio | 7,075.5 | 2.1 |
| spawn/done | hio | 42.7 | tokio-ct | 559.6 | 13.1 |
| spawn/many_batch | hio | 2,950 | smol | 8,561 | 2.9 |
| spawn/remote_wake | hio-mesh | 7,562 | - | - | - |
| spawn/yield_rt | hio | 15.8 | tokio-mt | 28.5 | 1.8 |
| timer/arm_cancel | hio | 11.9 | compio | 39.2 | 3.3 |
| timer/fire_batch | - | - | compio | 63,505.2 | - |
| timer/fire_batch_virtual | hio | 30,483.2 | tokio-ct | 390,849.2 | 12.8 |
| timer/timeout_ready | hio | 4.4 | compio | 1.9 | 0.4 |

#### macOS aarch64 · 12 цөм

Үйл явдлын реактор: kqueue. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 136,585.9 | tokio | 602,297.2 | 4.4 |
| spawn/blocking_round | hio | 4,599.8 | tokio | 8,026.2 | 1.7 |
| spawn/done | hio | 34.7 | smol | 226.1 | 6.5 |
| spawn/many_batch | hio | 1,378.5 | smol | 9,516.1 | 6.9 |
| spawn/remote_wake | hio-mesh | 7,275.5 | - | - | - |
| spawn/yield_rt | hio | 14.6 | tokio-mt | 32.2 | 2.2 |
| timer/arm_cancel | hio | 18.1 | compio | 42.8 | 2.4 |
| timer/fire_batch | - | - | compio | 59,246 | - |
| timer/fire_batch_virtual | hio | 21,384.5 | tokio-ct | 423,053.7 | 19.8 |
| timer/fire_sub_tick | hio | 314,776.7 | tokio-ct | 229,792 | 0.7 |
| timer/timeout_ready | hio | 2 | compio | 2.1 | 1 |

### Windows x86_64

#### Windows x86_64 · 8 цөм

Үйл явдлын реактор: iocp. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 303,671.3 | tokio | 851,762.4 | 2.8 |
| spawn/blocking_round | hio | 9,752.8 | tokio | 20,170.7 | 2.1 |
| spawn/done | hio | 61.8 | compio | 177.3 | 2.9 |
| spawn/many_batch | hio | 2,475.3 | compio | 8,819.2 | 3.6 |
| spawn/remote_wake | hio-mesh | 18,424.6 | - | - | - |
| spawn/yield_rt | hio | 25 | compio | 39.9 | 1.6 |
| timer/arm_cancel | hio | 55 | compio | 116.5 | 2.1 |
| timer/fire_batch | - | - | compio | 62,958.9 | - |
| timer/fire_batch_virtual | hio | 53,470.2 | tokio-ct | 670,465.7 | 12.5 |
| timer/fire_sub_tick | hio | 594,169.5 | tokio-ct | 325,423.5 | 0.5 |
| timer/timeout_ready | hio | 3.6 | compio | 4.3 | 1.2 |

### Windows aarch64

#### Windows aarch64 · 8 цөм

Үйл явдлын реактор: iocp. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 37,659.3 | tokio | 537,664.3 | 14.3 |
| spawn/blocking_round | hio | 7,244.5 | tokio | 36,877.1 | 5.1 |
| spawn/done | hio | 324.9 | compio | 1,084.9 | 3.3 |
| spawn/many_batch | hio | 13,951.7 | compio | 51,015.5 | 3.7 |
| spawn/remote_wake | hio-mesh | 40,413 | - | - | - |
| spawn/yield_rt | hio | 136.7 | compio | 157.5 | 1.2 |
| timer/arm_cancel | hio | 206.3 | compio | 432.3 | 2.1 |
| timer/fire_batch | - | - | smol | 90,818.4 | - |
| timer/fire_batch_virtual | hio | 244,905.8 | tokio-ct | 2,869,031.3 | 11.7 |
| timer/fire_sub_tick | hio | 3,290,586.7 | smol | 616,935 | 0.2 |
| timer/timeout_ready | hio | 13.3 | compio | 18.5 | 1.4 |
