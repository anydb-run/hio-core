### Linux x86_64

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 4.2 | slab | 3.5 | 0.8 |
| slab/dense_lookup_hot | hio-dense | 1.6 | slab | 1.6 | 1 |
| slab/gen_insert_remove | hio-gen | 4.4 | slotmap | 3.4 | 0.8 |
| slab/gen_lookup_hot | hio-gen | 1.8 | slotmap | 1.6 | 0.9 |
| slab/insert_remove | hio-slab | 8.5 | slotmap | 3.2 | 0.4 |
| slab/lookup_hot | hio-slab | 2.8 | slotmap | 1.4 | 0.5 |
| slab/paged_gen_insert_remove | hio-paged-gen | 12.1 | slab | 3.5 | 0.3 |
| slab/paged_gen_lookup_hot | hio-paged-gen | 2.5 | slotmap | 1.6 | 0.6 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 5.4 | slab | 2.8 | 0.5 |
| slab/dense_lookup_hot | hio-dense | 1.2 | slab | 1.2 | 1 |
| slab/gen_insert_remove | hio-gen | 6.9 | slab | 2.7 | 0.4 |
| slab/gen_lookup_hot | hio-gen | 1.6 | slotmap | 1.2 | 0.8 |
| slab/insert_remove | hio-slab | 8.9 | slab | 2.8 | 0.3 |
| slab/lookup_hot | hio-slab | 2.4 | slotmap | 1.2 | 0.5 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 4.7 | slab | 3.6 | 0.8 |
| slab/dense_lookup_hot | hio-dense | 2 | slab | 1.6 | 0.8 |
| slab/gen_insert_remove | hio-gen | 4.8 | slotmap | 3.6 | 0.8 |
| slab/gen_lookup_hot | hio-gen | 1.6 | slotmap | 1.7 | 1.1 |
| slab/insert_remove | hio-slab | 9.5 | slab | 4 | 0.4 |
| slab/lookup_hot | hio-slab | 3.3 | slotmap | 1.5 | 0.5 |
| slab/paged_gen_insert_remove | hio-paged-gen | 14.9 | slab | 3.4 | 0.2 |
| slab/paged_gen_lookup_hot | hio-paged-gen | 2.8 | slotmap | 1.5 | 0.5 |

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 3.4 | slab | 2.5 | 0.7 |
| slab/dense_lookup_hot | hio-dense | 1.1 | slab | 1.1 | 1 |
| slab/gen_insert_remove | hio-gen | 5.9 | slab | 2.5 | 0.4 |
| slab/gen_lookup_hot | hio-gen | 1.4 | slotmap | 1 | 0.8 |
| slab/insert_remove | hio-slab | 8.2 | slab | 2.5 | 0.3 |
| slab/lookup_hot | hio-slab | 2 | slotmap | 1 | 0.5 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 3.5 | slab | 2.6 | 0.7 |
| slab/dense_lookup_hot | hio-dense | 1.2 | slab | 1.2 | 1 |
| slab/gen_insert_remove | hio-gen | 3.6 | slab | 2.7 | 0.8 |
| slab/gen_lookup_hot | hio-gen | 1.6 | slotmap | 1.4 | 0.8 |
| slab/insert_remove | hio-slab | 8.9 | slab | 2.8 | 0.3 |
| slab/lookup_hot | hio-slab | 2 | slotmap | 1.2 | 0.6 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 4.3 | slab | 4.2 | 1 |
| slab/dense_lookup_hot | hio-dense | 1.6 | slab | 1.6 | 1 |
| slab/gen_insert_remove | hio-gen | 5.1 | slotmap | 3.1 | 0.6 |
| slab/gen_lookup_hot | hio-gen | 1.9 | slotmap | 1.7 | 0.9 |
| slab/insert_remove | hio-slab | 8.2 | slotmap | 3 | 0.4 |
| slab/lookup_hot | hio-slab | 2.8 | slab | 1.5 | 0.5 |
| slab/paged_gen_insert_remove | hio-paged-gen | 11.5 | slotmap | 3.5 | 0.3 |
| slab/paged_gen_lookup_hot | hio-paged-gen | 2.3 | slab | 1.6 | 0.7 |

#### Linux aarch64 · 1 core

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 14.7 | slab | 15.2 | 1 |
| slab/dense_lookup_hot | hio-dense | 10.6 | slab | 10.8 | 1 |
| slab/gen_insert_remove | hio-gen | 17.2 | slotmap | 15.2 | 0.9 |
| slab/gen_lookup_hot | hio-gen | 14.6 | slab | 10.7 | 0.7 |
| slab/insert_remove | hio-slab | 42.9 | slotmap | 15.1 | 0.4 |
| slab/lookup_hot | hio-slab | 24.3 | slab | 10.7 | 0.4 |
| slab/paged_gen_insert_remove | hio-paged-gen | 86.2 | slotmap | 15.1 | 0.2 |
| slab/paged_gen_lookup_hot | hio-paged-gen | 21.5 | slab | 11 | 0.5 |

### macOS aarch64

#### macOS aarch64 · 12 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 4 | slab | 1.5 | 0.4 |
| slab/dense_lookup_hot | hio-dense | 0.6 | slab | 0.6 | 1 |
| slab/gen_insert_remove | hio-gen | 3.9 | slab | 1.5 | 0.4 |
| slab/gen_lookup_hot | hio-gen | 0.8 | slab | 0.6 | 0.7 |
| slab/insert_remove | hio-slab | 6.1 | slab | 1.5 | 0.3 |
| slab/lookup_hot | hio-slab | 1.1 | slab | 0.6 | 0.5 |

#### macOS aarch64 · 12 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 1.7 | slab | 1.7 | 1 |
| slab/dense_lookup_hot | hio-dense | 0.6 | slab | 0.6 | 1 |
| slab/gen_insert_remove | hio-gen | 3 | slab | 1.7 | 0.6 |
| slab/gen_lookup_hot | hio-gen | 0.7 | slab | 0.6 | 0.8 |
| slab/insert_remove | hio-slab | 5.8 | slab | 1.7 | 0.3 |
| slab/lookup_hot | hio-slab | 1 | slab | 0.6 | 0.6 |
| slab/paged_gen_insert_remove | hio-paged-gen | 5.8 | slab | 1.7 | 0.3 |
| slab/paged_gen_lookup_hot | hio-paged-gen | 1.1 | slab | 0.6 | 0.5 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 3.4 | slab | 2.5 | 0.7 |
| slab/dense_lookup_hot | hio-dense | 1.5 | slab | 1.2 | 0.8 |
| slab/gen_insert_remove | hio-gen | 3.1 | slotmap | 2.3 | 0.7 |
| slab/gen_lookup_hot | hio-gen | 1.2 | slab | 1.2 | 1 |
| slab/insert_remove | hio-slab | 6.1 | slab | 2.4 | 0.4 |
| slab/lookup_hot | hio-slab | 2.1 | slab | 1.1 | 0.5 |
| slab/paged_gen_insert_remove | hio-paged-gen | 8.3 | slotmap | 2.3 | 0.3 |
| slab/paged_gen_lookup_hot | hio-paged-gen | 2.4 | slotmap | 1.1 | 0.5 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 8.6 | slab | 9.2 | 1.1 |
| slab/dense_lookup_hot | hio-dense | 6.4 | slab | 6.4 | 1 |
| slab/gen_insert_remove | hio-gen | 10.3 | slotmap | 9.2 | 0.9 |
| slab/gen_lookup_hot | hio-gen | 8.7 | slab | 6.4 | 0.7 |
| slab/insert_remove | hio-slab | 25.4 | slab | 9.2 | 0.4 |
| slab/lookup_hot | hio-slab | 14.3 | slab | 6.4 | 0.4 |
| slab/paged_gen_insert_remove | hio-paged-gen | 51.3 | slotmap | 9.2 | 0.2 |
| slab/paged_gen_lookup_hot | hio-paged-gen | 12.7 | slab | 6.4 | 0.5 |
