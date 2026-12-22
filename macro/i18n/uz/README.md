# hio_macro

hio jaraliy makro crate'i; `async fn` ni to'g'ridan-to'ri ishga tushiriladigan kirish nuqtasi yoki testga aylantiradi.

Makro kompilyatsiya davrida atributlar va funksiya imzolarini tahlil qilib, ularni sinkron o'ram funksiyaga ochadi: ichki qismida asl asinxron funksiya tani saqlanadi, tashqi qismida yadro soni va ijro rejimi bo'yicha runtime quriladi va boshqariladi. Atribut yoki imzo noqonuniy bo'lsa, makro xatolik bo'lgan token pozitsiyasida `compile_error!` generatsiya qiladi.

## Asosiy xususiyatlar

- Tashqi makro kutubxonalariga tayinmaydi: leksik tahlil va rekursiv tushirish parsining faqat standart kutubxona `proc_macro` dan foydalanadi, `syn`, `quote` kabi kutubxonalarga bog'liq emas.
- Parser mustaqil test qilinadi: `src/parse/` umumiy span va asl tokenlarni abstrakt qiladi; testlar `tests/parse.rs` da joylashgan va `proc_macro` serveridan mustaqil ishlaydi.
- Kompilyatsiya davrida atributlar tahlili: `core_cnt`, `mode`, `mock`, `crate` har biri bo'yicha tekshiriladi; takrorlanish, noma'lum yoki noqonuniy qiymatga ega atributlar mos tokenda xatolik beradi.
- Yakka yadro va simmetrik ko'p yadroli: `master` bitta muvofiqlashtiruvchi yadroda future ni boshqaradi va natijani o'z holida qaytaradi; `each` har bir yadro uchun bir nusxa future ni ishga tushiradi va barcha yadrolar natijalarini jamlaydi.
- Simulyatsion boshqaruv testlari: `mock = true` aniq `hio_mock::MockDriver` dan foydalanadi; testlar operatsion tizim scheduler'iga tegmasdan ishga tushiriladi.

## Fayl joylashuvi

- `src/lib.rs`: `main` va `test` atribut makrolarining ikkita kirish nuqtasi, shuningdek tokenlarni saqlash, kod fragmentlarini chiqarish va ochish logikasi.
- `src/parse/`: sof Rust rekursiv tushirish parser'i. `mod.rs` token modeli va umumiy yordamchi funksiyalarni aniqlaydi, `attr.rs` atribut parametrларini tahlil qiladi, `item.rs` `async fn` ni tahlil qiladi; tashqariga atribut sozlamasi `AttrCfg`, funksiya tavsifi `FnSpec` va span bilan xatolik `ParseErr` beriladi.

## Foydalanish va interfeys

`#[hio::main]` va `#[hio::test]` [hio](https://docs.rs/hio) fasad crate'i tomonidan standart o'ralgan `macro` xususiyati orqali qayta eksport qilinadi; shuningdek `hio_macro::main`, `hio_macro::test` ni to'g'ridan-to'ri yozish mumkin.

Ikkalasi ham faqat `async fn` ni bezash mumkin; ko'pi bilan bitta kontekst parametri qabul qiladi, umumiy parametrлар, `where` sharti, `self` qabul qiluvchi hamda `const`, `unsafe`, `extern` belgilarini qabul qilmaydi.

`#[hio::test]` `#[test]` yo'q bo'lsa avtomatik qo'shib qo'yadi va chaqiruvchining mavjud atributlari hamda ko'rinmasligini saqlab qoladi, shuning uchun `#[should_panic]` hali ham amal qiladi.

### Atribut parametrларі

- `core_cnt = N`: musbat butun yadro soni; o‘nlik, `0x`, `0o`, `0b` prefikslari hamda pastki chiziq ajratgichi qo‘llaniladi; faqat `mode = "each"` uchun mo‘ljallangan, `master` rejimida `N` yozilsa darhol xato beriladi.
- `core_cnt = "all"`: platforma topologiyasi ruxsat etadigan barcha mantiqiy yadroldan foydalaniladi. Faqat `mode = "each"` uchun mo‘ljallangan, `master` rejimida darhol xato beriladi.
- `core_cnt = "p_core"`: avvalroq unumdor yadrolardan foydalanadi; unumdor yadro bo'lmasa barcha ruxsat etilgan yadrolarga qaytadi. `master` faqat bog'lash yadrosini belgilash uchun ishlatadi, yadrolar soni doim 1.
- `mode = "master"`: standart rejim. Bitta muvofiqlashtiruvchi yadro bitta future ni boshqaradi va uning qaytarilgan qiymatini o'z holida qaytaradi.
- `mode = "each"`: har bir yadro o'z nusxasida future ni ishga tushiradi, 0-sonli yadro qiymatini qaytaradi. Qaytarish turi literal `Result<...>` bo'lsa, istalgan yadro `Err` qaytarsa umumiy xato qaytariladi; tip aliaskalar tan olinmaydi.
- `mock = true` yoki yalqing `mock`: faqat `#[hio::test]` uchun; `hio_mock::MockDriver` ga o'tadi, test crate'i [hio_mock](https://docs.rs/hio_mock) ga to'g'ridan-to'ri bog'liq bo'lishi kerak. `mode = "each"` yoki `core_cnt` bilan birga ishlatib bo'lmaydi.
- `mock = false`: simulyatsion boshqaruvni aniq o'chiradi, platforma runtime'idan foydalanadi.
- `crate = <identifikator>`: `hio` fasad crate'i alias bilan import qilinganda haqiqiy identifikatorni ko'rsatadi.

### Yakka yadro kirish nuqtasi

```rust
use std::io;

// Standart master rejimi: bitta muvofiqlashtiruvchi yadro future ni boshqaradi, qaytarilgan qiymat o'z holida chiqariladi
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Simmetrik ko'p yadroli

```rust
use std::io;

use hio::CoreCtx;

// 4 yadro har biridan bir nusha ishga tushiriladi; 0-sonli yadro qiymati qaytariladi, istalgan yadroda xato bo'lsa umumiy xato bo'ladi
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### Simulyatsion boshqaruv testlari

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// Aniq boshqaruvda ishlaydi, parametr Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### Har yadro uchun test

```rust
use hio::CoreCtx;

// Har bir yadro o'z nusxasida ishlaydi; CoreCtx core_idx, cpu va driver() ni taqdim etadi
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
