### Linux x86_64

#### Linux x86_64 · 4 πυρήνες

Μονάδα μέτρησης χρόνου: νανοδευτερόλεπτα (ns)· συντελεστής επιτάχυνσης = διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος / διάμεσος χρόνος εκτέλεσης hio.

| Σενάριο | Ταχύτερη υλοποίηση hio | Διάμεσος χρόνος εκτέλεσης hio | Καλύτερο ανταγωνιστικό προϊόν | Διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος | Συντελεστής επιτάχυνσης |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 22 | crossbeam | 21.6 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 42.8 | crossbeam-seg | 53 | 1.2 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 6,455,224 | crossbeam-seg | 4,721,902 | 0.7 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 7,415,933 | crossbeam | 8,507,543 | 1.1 |
| queue/one_round | hio-one | 2.1 | crossbeam | 21.5 | 10.4 |
| queue/spsc_round_b1024 | hio-spsc | 4.2 | rtrb | 5.1 | 1.2 |
| queue/spsc_seg_round | hio-spsc-seg | 4.2 | crossbeam-seg | 51.1 | 12.2 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,274,363 | crossbeam-seg | 5,577,300 | 4.4 |
| queue/spsc_xthread_b1024 | hio-spsc | 1,177,700 | rtrb | 628,712 | 0.5 |

#### Linux x86_64 · 8 πυρήνες

Μονάδα μέτρησης χρόνου: νανοδευτερόλεπτα (ns)· συντελεστής επιτάχυνσης = διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος / διάμεσος χρόνος εκτέλεσης hio.

| Σενάριο | Ταχύτερη υλοποίηση hio | Διάμεσος χρόνος εκτέλεσης hio | Καλύτερο ανταγωνιστικό προϊόν | Διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος | Συντελεστής επιτάχυνσης |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 11.6 | crossbeam | 11.3 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 28.9 | crossbeam-seg | 32.5 | 1.1 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 2,809,855 | crossbeam-seg | 2,469,190 | 0.9 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 9,146,637 | crossbeam | 2,514,035 | 0.3 |
| queue/one_round | hio-one | 1.8 | crossbeam | 11.3 | 6.2 |
| queue/spsc_round_b1024 | hio-spsc | 4.2 | rtrb | 4.3 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 3.7 | crossbeam-seg | 32.6 | 8.9 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,795,919 | crossbeam-seg | 3,913,346 | 2.2 |
| queue/spsc_xthread_b1024 | hio-spsc | 1,235,568 | crossbeam | 1,003,806 | 0.8 |

#### Linux x86_64 · 8 πυρήνες

Μονάδα μέτρησης χρόνου: νανοδευτερόλεπτα (ns)· συντελεστής επιτάχυνσης = διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος / διάμεσος χρόνος εκτέλεσης hio.

| Σενάριο | Ταχύτερη υλοποίηση hio | Διάμεσος χρόνος εκτέλεσης hio | Καλύτερο ανταγωνιστικό προϊόν | Διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος | Συντελεστής επιτάχυνσης |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 12.6 | crossbeam | 11.8 | 0.9 |
| queue/mpmc_seg_round | hio-mpmc-seg | 30 | crossbeam-seg | 35.4 | 1.2 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 4,446,030 | crossbeam-seg | 2,669,442 | 0.6 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 6,695,960 | crossbeam | 4,384,666 | 0.7 |
| queue/one_round | hio-one | 2.6 | crossbeam | 12.3 | 4.6 |
| queue/spsc_round_b1024 | hio-spsc | 6 | rtrb | 7.4 | 1.2 |
| queue/spsc_seg_round | hio-spsc-seg | 4.7 | crossbeam-seg | 36.8 | 7.8 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,212,618 | crossbeam-seg | 3,767,666 | 3.1 |
| queue/spsc_xthread_b1024 | hio-spsc | 5,140,944 | crossbeam | 2,196,281 | 0.4 |

#### Linux x86_64 · 4 πυρήνες

Μονάδα μέτρησης χρόνου: νανοδευτερόλεπτα (ns)· συντελεστής επιτάχυνσης = διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος / διάμεσος χρόνος εκτέλεσης hio.

| Σενάριο | Ταχύτερη υλοποίηση hio | Διάμεσος χρόνος εκτέλεσης hio | Καλύτερο ανταγωνιστικό προϊόν | Διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος | Συντελεστής επιτάχυνσης |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 11.2 | crossbeam | 11 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 27.7 | crossbeam-seg | 33.5 | 1.2 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 2,211,268 | crossbeam-seg | 1,983,639 | 0.9 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 5,283,009 | crossbeam | 644,585 | 0.1 |
| queue/one_round | hio-one | 1.5 | crossbeam | 10.9 | 7.2 |
| queue/spsc_round_b1024 | hio-spsc | 3.5 | rtrb | 3.6 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 3.2 | crossbeam-seg | 33.4 | 10.4 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,131,492 | crossbeam-seg | 1,898,479 | 1.7 |
| queue/spsc_xthread_b1024 | hio-spsc | 2,593,328 | rtrb | 208,293 | 0.1 |

#### Linux x86_64 · 8 πυρήνες

Μονάδα μέτρησης χρόνου: νανοδευτερόλεπτα (ns)· συντελεστής επιτάχυνσης = διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος / διάμεσος χρόνος εκτέλεσης hio.

| Σενάριο | Ταχύτερη υλοποίηση hio | Διάμεσος χρόνος εκτέλεσης hio | Καλύτερο ανταγωνιστικό προϊόν | Διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος | Συντελεστής επιτάχυνσης |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 12 | crossbeam | 11.2 | 0.9 |
| queue/mpmc_seg_round | hio-mpmc-seg | 28 | crossbeam-seg | 32.3 | 1.2 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 2,412,346 | crossbeam-seg | 4,405,126 | 1.8 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 9,382,254 | crossbeam | 6,361,206 | 0.7 |
| queue/one_round | hio-one | 1.8 | crossbeam | 11.3 | 6.3 |
| queue/spsc_round_b1024 | hio-spsc | 3.3 | rtrb | 4.1 | 1.2 |
| queue/spsc_seg_round | hio-spsc-seg | 3.5 | crossbeam-seg | 32.4 | 9.4 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,286,323 | crossbeam-seg | 3,590,456 | 2.8 |
| queue/spsc_xthread_b1024 | hio-spsc | 2,429,078 | crossbeam | 1,018,871 | 0.4 |

### Linux aarch64

#### Linux aarch64 · 6 πυρήνες

Μονάδα μέτρησης χρόνου: νανοδευτερόλεπτα (ns)· συντελεστής επιτάχυνσης = διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος / διάμεσος χρόνος εκτέλεσης hio.

| Σενάριο | Ταχύτερη υλοποίηση hio | Διάμεσος χρόνος εκτέλεσης hio | Καλύτερο ανταγωνιστικό προϊόν | Διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος | Συντελεστής επιτάχυνσης |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 42.5 | crossbeam | 30.4 | 0.7 |
| queue/mpmc_seg_round | hio-mpmc-seg | 48.9 | crossbeam-seg | 46.8 | 1 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 6,219,137 | crossbeam-seg | 5,554,215 | 0.9 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 7,662,581 | crossbeam | 5,350,414 | 0.7 |
| queue/one_round | hio-one | 20.5 | crossbeam | 32 | 1.6 |
| queue/spsc_round_b1024 | hio-spsc | 10.3 | rtrb | 11.6 | 1.1 |
| queue/spsc_seg_round | hio-spsc-seg | 13.2 | crossbeam-seg | 45.8 | 3.5 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,948,965 | crossbeam-seg | 6,313,937 | 3.2 |
| queue/spsc_xthread_b1024 | hio-spsc | 3,104,048 | rtrb | 678,882 | 0.2 |

#### Linux aarch64 · 1 πυρήνας

Μονάδα μέτρησης χρόνου: νανοδευτερόλεπτα (ns)· συντελεστής επιτάχυνσης = διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος / διάμεσος χρόνος εκτέλεσης hio.

| Σενάριο | Ταχύτερη υλοποίηση hio | Διάμεσος χρόνος εκτέλεσης hio | Καλύτερο ανταγωνιστικό προϊόν | Διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος | Συντελεστής επιτάχυνσης |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 104.4 | crossbeam | 102.1 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 175.5 | crossbeam-seg | 178.7 | 1 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 12,633,021 | crossbeam-seg | 15,300,313 | 1.2 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 39,532,969 | crossbeam | 7,474,687 | 0.2 |
| queue/one_round | hio-one | 36.9 | crossbeam | 99.2 | 2.7 |
| queue/spsc_round_b1024 | hio-spsc | 47 | rtrb | 62.7 | 1.3 |
| queue/spsc_seg_round | hio-spsc-seg | 60.9 | crossbeam-seg | 177.7 | 2.9 |
| queue/spsc_seg_xthread | hio-spsc-seg | 5,292,136 | crossbeam-seg | 13,799,271 | 2.6 |
| queue/spsc_xthread_b1024 | hio-spsc | 4,323,385 | rtrb | 4,107,604 | 1 |

### macOS aarch64

#### macOS aarch64 · 12 πυρήνες

Μονάδα μέτρησης χρόνου: νανοδευτερόλεπτα (ns)· συντελεστής επιτάχυνσης = διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος / διάμεσος χρόνος εκτέλεσης hio.

| Σενάριο | Ταχύτερη υλοποίηση hio | Διάμεσος χρόνος εκτέλεσης hio | Καλύτερο ανταγωνιστικό προϊόν | Διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος | Συντελεστής επιτάχυνσης |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 12.1 | crossbeam | 11.8 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 16.6 | crossbeam-seg | 15.1 | 0.9 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 1,404,750 | crossbeam-seg | 1,469,334 | 1 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 11,486,500 | crossbeam | 4,165,042 | 0.4 |
| queue/one_round | hio-one | 8.3 | crossbeam | 15.3 | 1.8 |
| queue/spsc_round_b1024 | hio-spsc | 4.7 | rtrb | 4.8 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 4.7 | crossbeam-seg | 15.1 | 3.2 |
| queue/spsc_seg_xthread | hio-spsc-seg | 162,541 | crossbeam-seg | 902,500 | 5.6 |
| queue/spsc_xthread_b1024 | hio-spsc | 210,334 | rtrb | 281,708 | 1.3 |

#### macOS aarch64 · 12 πυρήνες

Μονάδα μέτρησης χρόνου: νανοδευτερόλεπτα (ns)· συντελεστής επιτάχυνσης = διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος / διάμεσος χρόνος εκτέλεσης hio.

| Σενάριο | Ταχύτερη υλοποίηση hio | Διάμεσος χρόνος εκτέλεσης hio | Καλύτερο ανταγωνιστικό προϊόν | Διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος | Συντελεστής επιτάχυνσης |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 13.5 | crossbeam | 13.3 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 19.2 | crossbeam-seg | 17.1 | 0.9 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 1,792,375 | crossbeam-seg | 1,458,125 | 0.8 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 1,423,917 | crossbeam | 1,689,208 | 1.2 |
| queue/one_round | hio-one | 9.7 | crossbeam | 17.1 | 1.8 |
| queue/spsc_round_b1024 | hio-spsc | 5.7 | rtrb | 5.4 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 5.3 | crossbeam-seg | 17.1 | 3.3 |
| queue/spsc_seg_xthread | hio-spsc-seg | 929,209 | crossbeam-seg | 1,162,083 | 1.3 |
| queue/spsc_xthread_b1024 | hio-spsc | 374,167 | rtrb | 395,500 | 1.1 |

### Windows x86_64

#### Windows x86_64 · 8 πυρήνες

Μονάδα μέτρησης χρόνου: νανοδευτερόλεπτα (ns)· συντελεστής επιτάχυνσης = διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος / διάμεσος χρόνος εκτέλεσης hio.

| Σενάριο | Ταχύτερη υλοποίηση hio | Διάμεσος χρόνος εκτέλεσης hio | Καλύτερο ανταγωνιστικό προϊόν | Διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος | Συντελεστής επιτάχυνσης |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 16.2 | crossbeam | 14.6 | 0.9 |
| queue/mpmc_seg_round | hio-mpmc-seg | 33.2 | crossbeam-seg | 41.8 | 1.3 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 1,359,400 | crossbeam-seg | 1,615,500 | 1.2 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 1,165,300 | crossbeam | 1,118,800 | 1 |
| queue/one_round | hio-one | 1.4 | crossbeam | 15.1 | 10.9 |
| queue/spsc_round_b1024 | hio-spsc | 3.9 | rtrb | 4.1 | 1.1 |
| queue/spsc_seg_round | hio-spsc-seg | 3.9 | crossbeam-seg | 44.8 | 11.4 |
| queue/spsc_seg_xthread | hio-spsc-seg | 371,600 | crossbeam-seg | 1,628,300 | 4.4 |
| queue/spsc_xthread_b1024 | hio-spsc | 855,000 | rtrb | 233,800 | 0.3 |

### Windows aarch64

#### Windows aarch64 · 8 πυρήνες

Μονάδα μέτρησης χρόνου: νανοδευτερόλεπτα (ns)· συντελεστής επιτάχυνσης = διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος / διάμεσος χρόνος εκτέλεσης hio.

| Σενάριο | Ταχύτερη υλοποίηση hio | Διάμεσος χρόνος εκτέλεσης hio | Καλύτερο ανταγωνιστικό προϊόν | Διάμεσος χρόνος εκτέλεσης ανταγωνιστικού προϊόντος | Συντελεστής επιτάχυνσης |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 60.2 | crossbeam | 63.9 | 1.1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 111.3 | crossbeam-seg | 132.5 | 1.2 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 4,482,500 | crossbeam-seg | 5,293,400 | 1.2 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 3,597,800 | crossbeam | 3,071,000 | 0.9 |
| queue/one_round | hio-one | 22.5 | crossbeam | 63.8 | 2.8 |
| queue/spsc_round_b1024 | hio-spsc | 26.6 | rtrb | 34.6 | 1.3 |
| queue/spsc_seg_round | hio-spsc-seg | 34.3 | crossbeam-seg | 133 | 3.9 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,954,900 | crossbeam-seg | 4,973,900 | 2.5 |
| queue/spsc_xthread_b1024 | hio-spsc | 1,855,800 | crossbeam | 3,108,100 | 1.7 |
