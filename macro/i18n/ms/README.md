# hio_macro

crate makro proses hio, yang menghimpunkan `async fn` menjadi titik masuk atau ujian yang boleh terus dijalankan.

Makro menguraikan atribut dan tandatangan fungsi pada waktu kompilasi, kemudian mengembangkan menjadi fungsi pembungkus serentak: bahagian dalam mengekalkan tubuh fungsi asinkron asal, bahagian luar membina masa laksana mengikut bilangan teras dan mod eksekusi lalu menggerakkan ia. Jika atribut atau tandatangan tidak sah, makro menghasilkan `compile_error!` pada kedudukan tokem yang ralat.

## Ciri-ciri teras

- Tidak memperkenalkan pustaka makro luar: analisis leksikal dan penguraian turun rekurif hanya menggunakan pustaka piawai `proc_macro`, tanpa bergantung pada pustaka seperti `syn` atau `quote`.
- Pengurai boleh diuji secara berasingan: `src/parse/` menggunakan abstrak generik untuk rentang dan tokem mentah, ujian berada di `tests/parse.rs`, dijalankan tanpa pelayan `proc_macro`.
- Penguraian atribut pada waktu kompilasi: `core_cnt`, `mode`, `mock`, `crate` disahkan item demi item; atribut yang berulang, tidak diketahui, atau mempunyai nilai tidak sah akan dilaporkan ralat pada tokem berkenaan.
- Satu teras dan multi-teras simetri: `master` menggerakkan future pada satu teras penggerak dan mengembaliannnya seperti sedia kala; `each` menjalankan satu salinan future bagi setiap teras dan merumuskan keputusan setiap teras.
- Ujian pendorong simulasi: `mock = true` bertukar kepada `hio_mock::MockDriver` deterministik, membolehkan ujian dijalankan tanpa menyentuh penjadwal peranti pengendalian sistem.

## Susun atur fail

- `src/lib.rs`: dua pintu masuk makro atribut `main` dan `test`, serta logik penyimpanan tokem, penghantaran potongan kod dan pengembangan.
- `src/parse/`: pengurai turun rekurif Rust tulen. `mod.rs` mendefinisikan model tokem dan bantuan bersama, `attr.rs` menguraikan parameter atribut, `item.rs` menguraikan `async fn`; secara luaran memberikan konfigurasi atribut `AttrCfg`, penjelasan fungsi `FnSpec` dan ralat dengan rentang `ParseErr`.

## Penggunaan dan antaramuka

`#[hio::main]` dan `#[hio::test]` diekspor semula oleh crate fasad [hio](https://docs.rs/hio) di bawah ciri `macro` yang aktif secara lalai; boleh juga ditulis terus sebagai `hio_macro::main`, `hio_macro::test`.

Kedua-duanya hanya boleh mengubah suai `async fn`, menerima paling banyak satu parameter konteks, tidak menerima parameter generik, klausa `where`, penerima `self`, serta pendefinisi `const`, `unsafe`, `extern`.

`#[hio::test]` akan menambah `#[test]` secara automatik jika tiada, dan mengekalkan atribut serta kebolehlihatan sedia ada pemanggil, jadi `#[should_panic]` tetap berkesan.

### Parameter atribut

- `core_cnt = N`：bilangan teras integer positif, menyokong awalan perpuluhan, `0x`, `0o`, `0b` serta pemisah garis bawah; hanya digunakan untuk `mode = "each"`, penulisan `N` dalam mod `master` akan menyebabkan ralat terus.
- `core_cnt = "all"`：menggunakan semua teras logik yang dibenarkan oleh topologi platform. Hanya digunakan untuk `mode = "each"`, penggunaan dalam mod `master` akan menyebabkan ralat terus.
- `core_cnt = "p_core"`: mengutamakan teras prestasi; jika tiada teras prestasi, kembali kepada semua teras yang dibenarkan. `master` hanya menggunakannya untuk menentukan teras terikat, bilangan teras sentiasa 1.
- `mode = "master"`: mod lalai. Satu teras penggerak menggerakkan satu future dan mengembaliannya seperti sedia kala.
- `mode = "each"`: setiap teras menjalankan satu salinan future dan mengembalikan nilai teras nombor 0. Jika jenis pulangan ialah `Result<...>` secara literal, mana-mana teras yang mengembalikan `Err` akan menyebabkan keseluruhan mengembalikan ralat tersebut; alias jenis tidak diambil kira dalam pengecaman.
- `mock = true` atau tuliskan `mock` sahaja: khusus untuk `#[hio::test]`, bertukar kepada `hio_mock::MockDriver`, crate ujian mesti bergantung terus pada [hio_mock](https://docs.rs/hio_mock). Tidak boleh digunakan bersama dengan `mode = "each"` atau `core_cnt`.
- `mock = false`: secara eksplisit mematikan pendorong simulasi, menggunakan masa laksana platform.
- `crate = <penanda>`: apabila crate fasad `hio` diimport sebagai alias, nyatakan penanda sebenar.

### Titik masuk satu teras

```rust
use std::io;

// Mod master lalai: satu teras penggerak menggerakkan future, nilai pulangan dikeluarkan seperti sedia kala
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Multi-teras simetri

```rust
use std::io;

use hio::CoreCtx;

// 4 teras masing-masing menjalankan satu salinan; mengembalikan nilai teras nombor 0, jika mana-mana teras ralat maka keseluruhan ralat
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Ujian pendorong simulasi

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Dilaksanakan pada pendorong deterministik, parameter ialah Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Ujian setiap teras

```rust
use hio::CoreCtx;

// Setiap teras menjalankan satu salinan; CoreCtx menyediakan core_idx, cpu dan driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
