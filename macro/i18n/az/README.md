# hio_macro

hio prosedural makro crate, `async fn`-i birbaşa icra olunan giriş və ya testə çevirir.

Makro kompilyasiya mərhələsində atributları və funksiya imzalarını təhlil edib sinxron bəndə funksiyaya açılır: daxili qismdə orijinal asinxron funksiya bədənini saxlayır, xarici qismdə nüvə sayına və icra rejiminə uyğun işçə rejimini qurub onu idarə edir. Atribut və ya imza qanunsuz olduqda, makro səhv olan token mövqeyində `compile_error!` yaradır.

## Əsas xüsusiyyətlər

- Xarici makro kitabxanaları gətirilmir: leksik təhlil və rekurziv endirim təhlili yalnız standart kitabxana `proc_macro` istifadə edir, `syn`, `quote` kimi kitabxanalardan asılı deyil.
- Təhlilçi müstəqil şəkildə test edilə bilər: `src/parse/` ümumi tip abstraksiyası ilə aralıq və xam tokenləri modelə saxlayır, testlər `tests/parse.rs`-də yerləşir və `proc_macro` serverindən kənara işləyir.
- Kompilyasiya mərhələsində atribut təhlili: `core_cnt`, `mode`, `mock`, `crate` ardıcıllıqla yoxlanılır; təkrar, naməlum və ya qanunsuz qiymətli atributlar müvafiq token üzərində xəta verir.
- Tək nüvə və simmetrik çoxnüvə: `master` bir koordinasiya nüvəsində future-u idarə edib nəticəni olduğu kimi qaytarır; `each` hər nüvə üçün bir future icra edib bütün nüvə nəticələrini birləşdirir.
- Simulyasiya idarəçisi testi: `mock = true` deterministik `hio_mock::MockDriver`-a keçir, testlər əməliyyat sisteminin planlaşdırıcısına toxunmadan işlədilə bilər.

## Fayl yerləşməsi

- `src/lib.rs`: `main` və `test` ikisi atribut makro girişi, eləcə də token saxlama, kod parçalarının çıxarılması və açma məntiqi.
- `src/parse/`: saf Rust rekurziv endirim təhlilçisi. `mod.rs` token modelini və ümumi köməkçiləri təyin edir, `attr.rs` atribut parametrlərini təhlil edir, `item.rs` `async fn`-i təhlil edir; xaricə atribut konfiqurasiyası `AttrCfg`, funksiya təsviri `FnSpec` və aralıqlı xəta `ParseErr` verir.

## İstifadə və interfeys

`#[hio::main]` və `#[hio::test]` [hio](https://docs.rs/hio) fasad crate-i tərəfindən standart aktiv `macro` xüsusiyyəti ilə yenidən ixrac olunur; birbaşa `hio_macro::main`, `hio_macro::test` yazmaq da mümkündür.

Hər ikisi yalnız `async fn`-i bəzəyə bilər, maksimum bir kontekst parametri qəbul edir, ümumi tip parametrləri, `where` clausu, `self` qəbulçusu və `const`, `unsafe`, `extern` bəzəmələrini qəbul etmir.

`#[hio::test]` `#[test]` olmadıqda avtomatik əlavə edir və çağıran tərəfin mövcud atributları və görünürlüyünü saxlayır, buna görə `#[should_panic]` hələ də təsirli qalır.

### Atribut parametrləri

- `core_cnt = N`: müsbət tam ədəd nüvə sayı; onluq, `0x`, `0o`, `0b` prefikslərini və alt xəttlə ayırmanı dəstəkləyir; yalnız `mode = "each"` üçün nəzərdə tutulub, `master` rejimində `N` yazılmasında birbaşa xəta yaranır.
- `core_cnt = "all"`: platforma topologiyasının icazə verdiyi bütün məntiqi nüvələrdən istifadə olunur. Yalnız `mode = "each"` üçün nəzərdə tutulub, `master` rejimində birbaşa xəta yaranır.
- `core_cnt = "p_core"`: əvvəlcəliklə performansı nüvələrinə üstünlük verir; performansı nüvəsi olmadıqda bütün icazə verilən nüvələrə qaytarır. `master` onu yalnız bağlanacaq nüvəni müəyyən etmək üçün istifadə edir, nüvə sayı həmişə 1-dir.
- `mode = "master"`: defolt rejim. Bir koordinasiya nüvəsi bir future-u idarə edir və onun qaytarma dəyərini olduğu kimi qaytarır.
- `mode = "each"`: hər nüvə bir future icra edir, 0 nömrəli nüvənin dəyərini qaytarır. Qaytarma tipi literal `Result<...>` olduqda, istənilən nüvə `Err` qaytarırsa ümumi nəticə həmin xəta olur; tip alqasları tanıma prosesinə daxil deyil.
- `mock = true` və ya tək `mock`: yalnız `#[hio::test]` üçün istifadə olunur, `hio_mock::MockDriver`-a keçir, test crate-inin [hio_mock](https://docs.rs/hio_mock)-a birbaşa asılılığı tələb olunur. `mode = "each"` və ya `core_cnt` ilə eyni anda istifadə edilə bilməz.
- `mock = false`: simulyasiya idarəçisini açıq şəkildə bağlayır, platforma işçə rejimini istifadə edir.
- `crate = <identifikator>`: `hio` fasad crate-i alqa ilə import edildikdə, faktiki identifikatoru təyin edir.

### Tək nüvə girişi

```rust
use std::io;

// Defolt master rejimi: bir koordinasiya nüvəsi future-u idarə edir, qaytarma dəyəri olduğu kimi xaricə çıxır
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Simmetrik çoxnüvə

```rust
use std::io;

use hio::CoreCtx;

// 4 nüvənin hər biri bir future icra edir; 0 nömrəli nüvənin dəyəri qaytarılır, istənilən nüvə xəta verərsə ümumi nəticə xəta olur
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Simulyasiya idarəçisi testi

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Deterministik idarəçisi üzərində işləyir, parametrləri Rc<MockDriver>-dir
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Hər nüvə testi

```rust
use hio::CoreCtx;

// Hər nüvə bir future icra edir; CoreCtx core_idx, cpu və driver() verir
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
