# hio_macro

Krate makro prosedural hio yang merakit `async fn` menjadi entri atau uji yang dapat langsung dijalankan.

Makro menganalisis atribut dan tanda tangan fungsi pada waktu kompilasi, lalu memperluasnya menjadi fungsi pembungkus sinkron: di bagian dalam mempertahankan badan fungsi asinkron asli, di bagian luar membangun runtime berdasarkan jumlah core dan mode eksekusi, lalu menggerakkannya. Jika atribut atau tanda tangan tidak valid, makro menghasilkan `compile_error!` di posisi tokun yang bermasalah.

## Fitur Utama

- Tidak memperkenalkan pustaka makro eksternal: analisis leksikal dan parsing turunan rekursif hanya menggunakan pustaka standar `proc_macro`, tidak bergantung pada pustaka seperti `syn` atau `quote`.
- Parser dapat diuji secara independen: `src/parse/` menggunakan abstraksi generik untuk span dan tokun mentah; uji terletak di `tests/parse.rs` dan berjalan tanpa server `proc_macro`.
- Parsing atribut pada waktu kompilasi: `core_cnt`, `mode`, `mock`, `crate` diverifikasi satu per satu; atribut yang duplikat, tidak dikenal, atau bernilai tidak valid akan dilaporkan di tokun yang bersangkutan.
- Single-core dan simetris multi-core: `master` menggerakkan future di satu core koordinator dan mengembalikan hasil apa adanya; `each` menjalankan satu instance future per core, lalu menggabungkan hasil dari masing-masing core.
- Uji dengan driver simulasi: `mock = true` beralih ke `hio_mock::MockDriver` deterministik sehingga uji dapat berjalan tanpa menyentuh scheduler sistem operasi.

## Tata Letak Berkas

- `src/lib.rs`: dua entri makro atribut `main` dan `test`, serta logika penahanan tokun, emisi fragmen kode, dan ekspansi.
- `src/parse/`: parser turunan rekursif murni Rust. `mod.rs` mendefinisikan model tokun dan utilitas bersama; `attr.rs` menganalisis parameter atribut; `item.rs` menganalisis `async fn`; secara eksternal menyediakan konfigurasi atribut `AttrCfg`, deskripsi fungsi `FnSpec`, dan error dengan span `ParseErr`.

## Penggunaan dan Antarmuka

`#[hio::main]` dan `#[hio::test]` di-re-ekspor oleh krate facades [hio](https://docs.rs/hio) di bawah fitur `macro` yang diaktifkan secara default; dapat juga ditulis langsung sebagai `hio_macro::main`, `hio_macro::test`.

Keduanya hanya boleh memodifikasi `async fn`, menerima paling banyak satu parameter konteks, dan tidak menerima parameter generik, klausa `where`, penerima `self`, maupun modifikasi `const`, `unsafe`, `extern`.

`#[hio::test]` secara otomatis menambahkan `#[test]` jika belum ada, dan mempertahankan atribut serta visibilitas yang sudah ada di sisi pemanggil, sehingga `#[should_panic]` tetap berlaku.

### Parameter Atribut

- `core_cnt = N`：jumlah inti bilangan bulat positif, mendukung awalan desimal, `0x`, `0o`, `0b` dan pemisah garis bawah; hanya berlaku untuk `mode = "each"`, penulisan `N` pada `master` akan langsung menimbulkan galat。
- `core_cnt = "all"`：menggunakan semua inti logis yang diizinkan oleh topologi platform。Hanya berlaku untuk `mode = "each"`, pada `master` akan langsung menimbulkan galat。
- `core_cnt = "p_core"`: secara prioritas menggunakan core performa; jika tidak ada core performa, beralih ke seluruh core yang diizinkan. `master` hanya menggunakannya untuk menentukan core pengikatan; jumlah core selalu 1.
- `mode = "master"`: mode default. Satu core koordinator menggerakkan satu future dan mengembalikan nilainya apa adanya.
- `mode = "each"`: setiap core menjalankan satu instance future, mengembalikan nilai dari core 0. Jika tipe kembalian adalah `Result<...>` literal, salah satu core mengembalikan `Err` maka keseluruhan mengembalikan error tersebut; alias tipe tidak berpartisipasi dalam pengenalan.
- `mock = true` atau menulis `mock` polos: hanya digunakan pada `#[hio::test]`, beralih ke `hio_mock::MockDriver`; krate uji harus bergantung langsung pada [hio_mock](https://docs.rs/hio_mock). Tidak dapat digunakan bersamaan dengan `mode = "each"` atau `core_cnt`.
- `mock = false`: secara eksplisit menonaktifkan driver simulasi, menggunakan runtime platform.
- `crate = <identifer>`: ketika krate facades `hio` diimpor dengan alias, tentukan identifer aktualnya.

### Entri Single-Core

```rust
use std::io;

// Mode master default: satu core koordinator menggerakkan future, nilai kembalian diteruskan apa adanya
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Simetris Multi-Core

```rust
use std::io;

use hio::CoreCtx;

// 4 core masing-masing menjalankan satu instance; mengembalikan nilai core 0, jika ada core yang error maka keseluruhan error
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Uji Driver Simulasi

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Berjalan di atas driver deterministik, parameter berupa Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Uji Per-Core

```rust
use hio::CoreCtx;

// Setiap core menjalankan satu instance; CoreCtx menyediakan core_idx, cpu, dan driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
