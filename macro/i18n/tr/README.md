# hio_macro

hio'nun süreç makrosu crate'i; `async fn`'yi doğrudan çalıştırılabilir bir giriş noktasına veya teste dönüştürür.

Makro, derleme aşamasında öznitelikleri ve fonksiyon imzalarını çözümleyip senkron bir sarmalayıcıya genişletir: iç kısımda orijinal asenkron gövde korunur, dış kısımda çekirdek sayısı ve çalıştırma moduna göre çalışma zamanı inşa edilip sürülür. Öznitelik veya imza geçersiz olduğunda makro, hatalı token konumunda `compile_error!` üretir.

## Temel Özellikler

- Dış makro kütüphanesi getirilmez: sözdizimi analizi ve geriye-çalma ayrıştırma yalnızca standart kütüphanedeki `proc_macro` ile yapılır; `syn`, `quote` gibi kütüphanelere bağımlılık yoktur.
- Ayrıştırıcı bağımsız test edilebilir: `src/parse/`, kapsamları (span) ve ham token'ları generics üzerinden soyutlar; testler `tests/parse.rs` içindedir ve `proc_macro` sunucusundan bağımsız çalışır.
- Derleme aşaması öznitelik ayrıştırması: `core_cnt`, `mode`, `mock`, `crate` kalem kalem doğrulanır; yinelenen, bilinmeyen ya da geçersiz değerli öznitelikler ilgili token konumunda hata bildirir.
- Tek çekirdek ve simetrik çok çekirdek: `master`, tek koordinatör çekirdekte future'ü sürüp sonucu olduğu gibi döndürür; `each`, her çekirdekte birer future çalıştırıp sonuçları birleştirir.
- Simülasyon sürücü testleri: `mock = true` belirlenimci `hio_mock::MockDriver` kullanır; testler işletim sistemi zamanlayıcısına dokunmadan çalıştırılabilir.

## Dosya Düzeni

- `src/lib.rs`: `main` ve `test` için iki öznitelik makro girişi; token saklama, kod parçacığı yayımı ve genişletme mantığı.
- `src/parse/`: Saf Rust geriye-çalma ayrıştırıcı. `mod.rs` token modelini ve ortak yardımcılarını tanımlar, `attr.rs` öznitelik parametrelerini ayrıştırır, `item.rs` `async fn` ifadelerini ayrıştırır; dışa öznitelik yapılandırması `AttrCfg`, fonksiyon betimi `FnSpec` ve kapsamlı hata `ParseErr` sunulur.

## Kullanım ve Arayüz

`#[hio::main]` ve `#[hio::test]`, varsayılan olarak etkin `macro` özelliği altında [hio](https://docs.rs/hio) cephe crate'inden yeniden dışa aktarılır; doğrudan `hio_macro::main`, `hio_macro::test` şeklinde de yazılabilir.

Her ikisi de yalnızca `async fn`'yi süsleyebilir; en fazla bir bağlam parametresi kabul edilir. Generik parametreler, `where` ifadeleri, `self` alıcılar ve `const`, `unsafe`, `extern` sıfatları kabul edilmez.

`#[hio::test]`, `#[test]` bulunmadığında otomatik ekler; çağıranda zaten var olan öznitelikleri ve görünürlüğü koruduğundan `#[should_panic]` hâlâ geçerlidir.

### Öznitelik Parametreleri

- `core_cnt = N`: pozitif tam sayı çekirdek sayısı; onluk, `0x`, `0o` ve `0b` önekleri ile alt çizgi ayırıcıları desteklenir; yalnızca `mode = "each"` için geçerlidir, `master` modunda `N` yazılması doğrudan hata verir.
- `core_cnt = "all"`: platform topolojisinin izin verdiği tüm mantıksal çekirdekleri kullanır. Yalnızca `mode = "each"` için geçerlidir, `master` modunda doğrudan hata verir.
- `core_cnt = "p_core"`: Öncelikli olarak performans çekirdeklerini kullanır; performans çekirdeği yoksa izin verilen tüm çekirdeklerine geri döner. `master` yalnızca bağlı çekirdeği belirlemek için kullanır; çekirdek sayısı her zaman 1'dir.
- `mode = "master"`: Varsayılan mod. Tek koordinatör çekirdek bir future sürer ve dönüş değerini olduğu gibi geri verir.
- `mode = "each"`: Her çekirdek birer future çalıştırır; 0 numaralı çekirdeğin değeri döndürülür. Dönüş tipi sözde `Result<...>` olduğunda, herhangi bir çekirdek `Err` döndürürse tüm fonksiyon o hatayı döndürür; tip takma adları tanınmaz.
- `mock = true` veya sade `mock`: Yalnızca `#[hio::test]` ile kullanılabilir; `hio_mock::MockDriver` devreye alınır. Test crate'i [hio_mock](https://docs.rs/hio_mock) paketine doğrudan bağımlılık eklemelidir. `mode = "each"` veya `core_cnt` ile birlikte kullanılamaz.
- `mock = false`: Simülasyon sürücüsünü açıkça kapatır; platform çalışma zamanı kullanılır.
- `crate = <tanımlayıcı>`: `hio` cephe crate'i takma adla içe aktarıldığında, gerçek tanımlayıcıyı belirtir.

### Tek Çekirdek Girişi

```rust
use std::io;

// Varsayılan master modu: tek koordinatör çekirdek future'ü sürer, dönüş değeri olduğu gibi dışarı verilir
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Simetrik Çok Çekirdek

```rust
use std::io;

use hio::CoreCtx;

// 4 çekirdek sırayla birer future çalıştırır; 0 numaralı çekirdeğin değeri döndürülür, herhangi bir çekirdek hatası olursa bütün fonksiyon hatayla döner
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Simülasyon Sürücü Testleri

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Belirlenimci sürücüde çalıştırılır; parametre Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Çekirdek Başına Test

```rust
use hio::CoreCtx;

// Her çekirdek birer future çalıştırır; CoreCtx; core_idx, cpu ve driver() sağlar
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
