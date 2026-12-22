### Linux x86_64

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.8 | - | - | - |
| sync/mpsc_pair | hio | 20 | tokio-ct | 120.8 | 6.1 |
| sync/mutex_lock | hio | 6.4 | tokio-ct | 76.5 | 12 |
| sync/notify_pingpong | hio | 69 | tokio-ct | 320.9 | 4.6 |
| sync/oneshot_rt | hio | 31.1 | tokio-ct | 72.5 | 2.3 |
| sync/rwlock_read | hio | 6.6 | tokio-ct | 59.5 | 9.1 |
| sync/rwlock_write | hio | 6.2 | tokio-ct | 60.5 | 9.7 |
| sync/sem_round | hio | 8.6 | tokio-ct | 73.7 | 8.5 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.7 | - | - | - |
| sync/mpsc_pair | hio | 17.8 | tokio-ct | 80.9 | 4.5 |
| sync/mutex_lock | hio | 5.7 | tokio-ct | 43.1 | 7.5 |
| sync/notify_pingpong | hio | 80.6 | tokio-ct | 196.4 | 2.4 |
| sync/oneshot_rt | hio | 26.6 | tokio-ct | 43.8 | 1.6 |
| sync/rwlock_read | hio | 6.1 | tokio-ct | 38.8 | 6.4 |
| sync/rwlock_write | hio | 5.6 | tokio-ct | 39.9 | 7.2 |
| sync/sem_round | hio | 7.9 | tokio-ct | 42.8 | 5.4 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 1.2 | - | - | - |
| sync/mpsc_pair | hio | 29.9 | tokio-ct | 111 | 3.7 |
| sync/mutex_lock | hio | 11.3 | tokio-ct | 47.3 | 4.2 |
| sync/notify_pingpong | hio | 115.4 | tokio-ct | 257.3 | 2.2 |
| sync/oneshot_rt | hio | 35.3 | tokio-ct | 51.5 | 1.5 |
| sync/rwlock_read | hio | 10 | tokio-ct | 47.1 | 4.7 |
| sync/rwlock_write | hio | 11.1 | tokio-ct | 43.9 | 4 |
| sync/sem_round | hio | 14.1 | tokio-ct | 46.2 | 3.3 |

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.6 | - | - | - |
| sync/mpsc_pair | hio | 18.2 | tokio-ct | 73.9 | 4.1 |
| sync/mutex_lock | hio | 5.4 | tokio-ct | 37.9 | 7.1 |
| sync/notify_pingpong | hio | 74.7 | tokio-ct | 191.7 | 2.6 |
| sync/oneshot_rt | hio | 58.1 | tokio-ct | 65 | 1.1 |
| sync/rwlock_read | hio | 5.5 | tokio-ct | 35.6 | 6.4 |
| sync/rwlock_write | hio | 4.9 | tokio-ct | 35.8 | 7.3 |
| sync/sem_round | hio | 7.8 | tokio-ct | 40.7 | 5.2 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.7 | - | - | - |
| sync/mpsc_pair | hio | 21.4 | tokio-ct | 82.2 | 3.8 |
| sync/mutex_lock | hio | 5.9 | tokio-ct | 42.6 | 7.2 |
| sync/notify_pingpong | hio | 74.3 | tokio-ct | 204.8 | 2.8 |
| sync/oneshot_rt | hio | 26.1 | tokio-ct | 44.1 | 1.7 |
| sync/rwlock_read | hio | 6 | tokio-ct | 38.4 | 6.4 |
| sync/rwlock_write | hio | 5.6 | tokio-ct | 39.8 | 7.1 |
| sync/sem_round | hio | 8.5 | tokio-ct | 42.5 | 5 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 1 | - | - | - |
| sync/mpsc_pair | hio | 22.8 | tokio-ct | 124 | 5.4 |
| sync/mutex_lock | hio | 7.6 | tokio-ct | 67.4 | 8.9 |
| sync/notify_pingpong | hio | 89.3 | tokio-ct | 301.3 | 3.4 |
| sync/oneshot_rt | hio | 37.7 | tokio-ct | 78.6 | 2.1 |
| sync/rwlock_read | hio | 6.3 | tokio-ct | 60.2 | 9.6 |
| sync/rwlock_write | hio | 6.7 | tokio-ct | 62.2 | 9.3 |
| sync/sem_round | hio | 9 | tokio-ct | 61.2 | 6.8 |

#### Linux aarch64 · 1 core

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 2.9 | - | - | - |
| sync/mpsc_pair | hio | 136.6 | tokio-ct | 613.9 | 4.5 |
| sync/mutex_lock | hio | 39.2 | tokio-ct | 312.7 | 8 |
| sync/notify_pingpong | hio | 583.6 | tokio-ct | 1,722 | 3 |
| sync/oneshot_rt | hio | 195.6 | tokio-ct | 349.9 | 1.8 |
| sync/rwlock_read | hio | 37.8 | tokio-ct | 303.3 | 8 |
| sync/rwlock_write | hio | 38.9 | tokio-ct | 309.3 | 7.9 |
| sync/sem_round | hio | 67.2 | tokio-ct | 312.9 | 4.7 |

### macOS aarch64

#### macOS aarch64 · 12 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.3 | - | - | - |
| sync/mpsc_pair | hio | 7 | tokio-ct | 144.1 | 20.7 |
| sync/mutex_lock | hio | 2.6 | tokio-ct | 123.9 | 47.9 |
| sync/notify_pingpong | hio | 44.5 | tokio-ct | 566.2 | 12.7 |
| sync/oneshot_rt | hio | 15.7 | tokio-ct | 125.3 | 8 |
| sync/rwlock_read | hio | 3.7 | tokio-ct | 123.4 | 33.5 |
| sync/rwlock_write | hio | 2.6 | tokio-ct | 123.7 | 47.2 |
| sync/sem_round | hio | 4.2 | tokio-ct | 123.9 | 29.5 |

#### macOS aarch64 · 12 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.3 | - | - | - |
| sync/mpsc_pair | hio | 7.4 | tokio-ct | 145.8 | 19.6 |
| sync/mutex_lock | hio | 2.8 | tokio-ct | 126.9 | 45.8 |
| sync/notify_pingpong | hio | 44.7 | tokio-ct | 560.6 | 12.5 |
| sync/oneshot_rt | hio | 13.4 | tokio-ct | 127.2 | 9.5 |
| sync/rwlock_read | hio | 4 | tokio-ct | 125.1 | 31.2 |
| sync/rwlock_write | hio | 2.4 | tokio-ct | 124.6 | 51 |
| sync/sem_round | hio | 3.5 | tokio-ct | 126.7 | 36.2 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.6 | - | - | - |
| sync/mpsc_pair | hio | 20.8 | tokio-ct | 111.9 | 5.4 |
| sync/mutex_lock | hio | 5.3 | tokio-ct | 66.5 | 12.6 |
| sync/notify_pingpong | hio | 68.9 | tokio-ct | 302.7 | 4.4 |
| sync/oneshot_rt | hio | 81.6 | tokio-ct | 110.9 | 1.4 |
| sync/rwlock_read | hio | 5.8 | tokio-ct | 56.5 | 9.7 |
| sync/rwlock_write | hio | 5.5 | tokio-ct | 67.7 | 12.4 |
| sync/sem_round | hio | 7.9 | tokio-ct | 63.1 | 8 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 2.3 | - | - | - |
| sync/mpsc_pair | hio | 98.2 | tokio-ct | 440.4 | 4.5 |
| sync/mutex_lock | hio | 26.3 | tokio-ct | 252.6 | 9.6 |
| sync/notify_pingpong | hio | 369.3 | tokio-ct | 1,257 | 3.4 |
| sync/oneshot_rt | hio | 504.3 | tokio-ct | 691.3 | 1.4 |
| sync/rwlock_read | hio | 25.9 | tokio-ct | 243.3 | 9.4 |
| sync/rwlock_write | hio | 24.2 | tokio-ct | 246 | 10.2 |
| sync/sem_round | hio | 42.6 | tokio-ct | 247.9 | 5.8 |
