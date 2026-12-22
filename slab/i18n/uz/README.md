# hio_slab

hio ish vaqtining past xotira asosiy qatlami: yadroli tadbir sikli uchun invaziv kutilish zanjirini, sahifalanib boshqariladigan yo'ldagi slotlarni, chet orqali qismatlashiladigan tayyor kalitlarni hamda signal obunasi slot jadvalini ta'minlaydi.

Yakuniy tizim chaqiruvlari qaytarishgacha bufferlar va platforma strukturalarini ushlab turadi, lekin vazifa avval bekor qilinishi mumkin; jadvallovchi o'rgatuvchilarni avval-avval chiqish tartibida to'liq bo'shatishi va yadro faqat bir marta xabar beradigan chet hodisalarini foydalanuvchi tomonda qoldirishi kerak. Barcha bu strukturalar faqat bitta yadroga tegishli va potoklar orasida qismatlashilmaydi.

## Ijrodahoqatli baholash

${ ./bench.md }

## Asosiy xususiyatlar

- Intruziv kutish zanjiri: `LinkNode` 16 bayt egallaydi va oldingi/keyingi ko‘rsatkichlar hamda qat’iy ofset orqali joylashuvi aniqlanadi; bog‘langan ro‘yxat elementlarga egalik qilmaydi, `DrainGuard` sentinel yordamida qayta kirishga xavfsiz FIFO bo‘shatishni amalga oshiradi, callback’lar esa sentinel’dan keyin ham navbatga qo‘shishda davom etishi mumkin.
- Jarayondagi slot: `InFlightSlot` aynan 64 bayt, `SlotCtx` 0-ofsetda joylashgan, platformaning qoplama tuzilmasi slot manzilini to‘g‘ridan-to‘g‘ri OS yadrosiga topshirishi mumkin.
- Orphan yuklari: bekor qilinganda hajmi 24 baytdan va tekislanishi 8 baytdan oshmaydigan yuklar inline saqlanadi, qolganlari boksga solinadi; ikkalasi ham faqat yakunlanish kelganda bo‘shatiladi, destruktor esa egalik qiluvchi protsessor yadrosida bajariladi.
- Sahifali plita: har bir sahifa 4KB, 64 ta slot sig'adi, `hio_trait::BitDir` birinchi bitmap so'rasini ichki yechim qiladi, har birida bitta `trailing_zeros` yordamida bo'sh sahifa va bo'sh slot topiladi.
- Moslashuvchan qaytarish: `PagedSlab::reclaim_idle` faol slotlar sonini `hio_trait::EwmaWatermark` orqali baholaydi, faqat maskasi to'liq to'la bo'lgan sahifalarni qaytaradi.
- ABA'dan himoya: sahifani qaytarishda `gen_floor`ni qayta tushish qoidasiga ko'ra oldinga suriladi, yangi sahifa yangiroq koddan boshlanadi, kechikkan yakunlash qayta ishlatilgan slotga tegmaydi.
- Avlodli zich slot jadvali: `GenSlab<T>` qiymatlarni `entry_li` orqali zich saqlaydi, bo'sh indekslar zanjir sifatida bo'sh slotlar o'ziga joylashtiriladi, `u64` yukida har slot faqat 16 bayt egallaydi; kalit bo'yicha O(1) yechim. `iter` / `iter_mut` kalit bilan yo'riqlash; kod chegaraga yetganda 1 ga qaytadi, slotlar doim qayta ishlatiladigan, `reset` / `drain` har bir indeks uchun mustaqil keyingi avlodni saqlaydi, qayta qurilganda eski kalitlar bekor bo'ladi.
- Tekis slot jadvali: `Slab<T>` `u32` indeksi orqali manzil oladi, qiymatlar uzluksiz joylashtiriladi, bo'sh indekslar zanjir sifatida bo'sh slotlar o'ziga joylashtiriladi, joylash eng yaqin bo'sh joyni qayta ishlatadi; ushlagichlar kod olib qilmaydi, mavjud referens soni himoyasiga ega egaga beriladi, barqaror holatda ajratish bo'lmaydi.
- Zaif xus jadvali: `WeakHookList<T>` zaif xuslarni qayta ishlatiladigan kuchli ushlagich bufferiga ko'taradi, barqaror muddatlarda ajratish bo'lmaydi; `take_live` / `give_back` qaytishlarni qarz tashqarisida bajarishini ta'minlaydi, `has_reclaim` bo'sh sikl o'rgatuvchi hali kerakligini aniqlashini imkon beradi.
- Buffer tiklash g'vardi: `RawGuard` va har xil turlangan g'vardlar `hio_trait` da joylashgan, destruktor yoki aniq tiklashda token qayta quriladi; slot jadvalining o'zi buffer shartnomasining amaliga bog'liq emas.
- Kechiktirilgan ish navbati: `DeferQueue<O, T>` `RefCell` orqali yadro uchun kutayotgan elementlarni saqlaydi, ushlagich sikl qarz olinganda destruktor bo'lsa, ozod qilish ishini keyingi muddatga qo'yadi; to'liq bo'shatish avval navbatni butunlay olib chiqadi, qaytishlar qayta kirish bilan navbatga qo'shilsa bo'ladi.
- Tayyor kalit: `ReadyKey` slot indeksi va kodni bitta 64 bitlik so'rga siqadi, `encode` / `decode` — epoll `udata`, kqueue `udata` va yakuniy kalit uchun umumiy ABI; `GEN_MAX` va `READY_PER_SEG` kod yuqori chegarasi va har bir segmentdagi slot sonini belgilaydi.
- Signal slot jadvali: `SignalTable` 8 baytli `ReadyKey` bilan slotlarni qayta ishlatadi, signal turi bo'yicha yadro arm hisobini saqlaydi, yuborilishi kutilayotgan signallarni, xatoliklarni va o'rgatuvchilarni keshlaydi; ozod qilish faqat bitta qidiruvni talab qiladi.
- Portativ asos: `#![no_std]` + `alloc` bilan yig'iladi, `hio_trait` dan tashqari hech qanday qulf, atomar yoki yadro orasida qismatlashiladigan tur kiritilmaydi; faqat Unix va Windows platforma ajratish va virtual xotira commit'dan foydalanadi, operatsion tizim nishon bo'lmasa global ajratgichga qaytadi.
- Sahifali avlodli obyektlar slot jadvali: `PagedGenSlab<T>` istalgan qiymat `T`ni `[MaybeUninit<T>; 64]`, 64 bitli band bitmap `occ` va hierarxik bitmap `hole` (`BitDir`) orqali saqlaydi, `Option<T>` diskriminator xarajatini olib tashlaydi; `reclaim_idle` `PagedSlab` bilan EWMA darajasini qismatlashtiradi, o'tki yuklanishdan keyin sahifalarni saqlab qoladi, darhol takrorlash o'chirish/yoqish qilmasdan.
- Kompilyatsiya vaqtida belgilanadigan maket: muhim tuzilmalarning bayt hajmi va tekislanishi `assert_size!` hamda `assert_align!` bilan qat’iy belgilanadi.

## Xususiyat eshigi

- `std` (standart): faqat `hio_trait/std` ni o'tkazib yuboradi, mezbon yig'ish xulushi o'zgarmaydi.
- Standart xususiyatlar o'chirilgandan so'ng, crate `#![no_std]` + `alloc` bilan yig'iladi, `target_os = "none"` da qayta ishlatish mumkin; platforma virtual xotira commit global ajratgichga tushadi.

## Fayl tuzilishi

- `src/lib.rs`: modul eksportlari, ommaviy turlarning barchasi crate ildizidan import qilinadi.
- `src/list.rs`: `LinkNode`, `IntrusiveList` va `DrainGuard`.
- `src/slot.rs`: 64 baytli `InFlightSlot`, generatsiya kaliti va orphan yuk konteksti.
- `src/paged.rs`: 4 KB sahifalar, ikki darajali bit xarita va sahifa darajasidagi qaytarish.
- `src/paged_gen.rs`: 64 slot `[MaybeUninit<T>; 64]` sahifali avlodli slot jadvali `PagedGenSlab<T>` va `SlabKey`.
- `src/gen_slab.rs`: avlodli zich slot jadvali `GenSlab<T>`.
- `src/slab.rs`: `u32` indeksi orqali manzil olishchi tekis slot jadvali `Slab<T>`.
- `src/defer.rs`: yadro kechiktirilgan ish navbati `DeferQueue` va ego aniqlash `DeferOwner`.
- `src/weak_hook.rs`: zaif xus jadvali `WeakHookList` va bo'sh sig'im chegarasi `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` va `READY_PER_SEG`.
- `src/signal.rs`: signal obunasi slot jadvali `SignalTable` va so'roq natijasi `SignalPoll`.
- `src/waker.rs`: yechilik slot o'rgatuvchisi `WakerSlot`, toza xavfsiz `Cell<Option<Waker>>` orqali stekdagi kutilish tuguniga qarz tashqarisida o'rgatuvchi almashtirish va qaytarish imkonini beradi.
- `src/weak_hook.rs`: `WeakHookList<T>` zaif xus registrasi, kesish, to'liq bo'shatish va bo'sh sig'imni qaytarishni qo'llab-quvvatlaydi.
- `examples/slab_basic.rs`: to‘liq ishlaydigan demo.

## Foydalanish va interfeys

```rust
//! `hio_slab` asosiy qurilmalarining mashqi: invaziv kutilish zanjiri va sahifali yo'ldagi slotlar.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::Waker,
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  SLOT_PER_PAGE, SlotState,
};

/// 24 baytdan oshgan yuki uchun ichki yechim osir chegarasi, `Rc` orqali uni `!Send` qiladi.
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// Doimiy ofsetda bog'lanish tugunini ichki yechim qilib saqlovchi kutuvchi.
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// XAVFSIZLIK: `Waiter` butun hayot davri ichida `node` bu bayt ofsetini saqlab turadi,
// va har bir bog'langan kutuvchi doimiy `Box` da joylashgan, ko'chmaydi.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Invaziv zanjir: doimiy kutuvchilar oxiridan navbatga kiradi, g'vard avval-avval chiqish tartibida to'liq bo'shatadi,
  // destruktor sentineli zanjirdan yechadi.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // XAVFSIZLIK: qutidagi kutuvchilar butun bo'shatish davri doimiy bo'lib qoladi,
    // va bu zanjirga faqat birta marta bog'lanadi.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // XAVFSIZLIK: sentineli g'vard jonli davri ichida doimiy bo'lib qoladi, boshlang'ida bog'lanmagan,
  // va g'vard destruktor bo'lganda zanjir qarz olinmagan.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // XAVFSIZLIK: chiqarilgan kutuvchi hali `waiter_li` tomonidan ushlab turiladi, uning hayot davri sikldan uzunroq,
    // va uni doimiy bo'lib turadi.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Yo'ldagi slotlar: mustaqil slot `arm` ni namoyish qiladi; sahifali slot jadvali avlod himoyali kalitlar beradi,
  // va to'liq bo'sh sahifalarni qaytaradi.
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // Tashlab qo'yilgan future inline buferdan katta yukni topshiradi. Slot uni boxlash orqali qabul qiladi,
  // faqat yadro completion yetib kelgandagina ajratiladi.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    let (released, displaced) = slot.abandon(orphan);
    assert!(!released);
    drop(displaced);
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.live_page_cnt() * 4096, 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );
}
```

To'liq demo: [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs).

## Interfeys

### Intruziv bog‘langan ro‘yxat

`LinkTarget` ichiga joylashtirilgan `LinkNode`ning `NODE_OFFSET` bayt ofsetini bildiradi; qiymat ro‘yxatga qo‘shilgach, uning manzili o‘zgarmas bo‘lishi shart, demoda bu `Box` va pin orqali ta’minlanadi.

`IntrusiveList<T>` elementlarga egalik qilmaydi, faqat tugun ko‘rsatkichlarini o‘zgartiradi.

- `new` / `is_empty`: bo‘sh ro‘yxat yaratadi va uning bo‘shligini tekshiradi.
- `push_back` / `push_front`: ro‘yxatning oxiriga yoki boshiga qo‘shadi, chaqiruvchi tomon maqsadning mahkamlanganini va boshqa ro‘yxatga kiritilmaganini kafolatlaydi.
- `peek_front`: zanjir boshidagi maqsadni o'qish, zanjirdan uzmasdan.
- `pop_front` / `pop_back`: ro‘yxatdan ajratadi va maqsadni qaytaradi.
- `remove`: belgilangan maqsadni konstanta vaqtda ajratadi, ro‘yxatga kiritilmagan bo‘lsa `false` qaytaradi.
- `detach_all`: butun ro‘yxatni konstanta vaqtda olib qo‘yadi, asl ro‘yxat bo‘shatiladi.

`DrainGuard::new` ro‘yxat oxiriga sentinel qo‘shadi, `pop_next` sentinel’dan oldingi elementlarni ketma-ket qaytaradi; guard destruktorida sentinel olib tashlanadi. Bo‘shatish davomida callback’lar faqat `push_back` yoki `remove`ni chaqirishi mumkin, yangi elementlar sentinel’dan keyin joylashadi va joriy aylanishni uzaytirmaydi.

### Jarayondagi slotlar

`SlotState` `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` va `OrphanNotif` qiymatlaridan iborat.

`InFlightSlot` qat’iy 64 bayt bo‘lib, holat va orphan belgisi bir baytga sig‘dirilgan.

- `new`: belgilangan generatsiya qiymatiga ega bo‘sh slot yaratadi.
- `arm`: slot bo‘sh holatdan `Submitted` holatiga o‘tadi, operatsiya turi va yordamchi belgilarni yozadi.
- `register_waker` / `complete` / `complete_notif`: uyg‘otuvchini ro‘yxatdan o‘tkazadi va yakunlanishni qo‘llaydi; ikki bosqichli operatsiya avval `PendingNotif` holatiga o‘tadi, ikkinchi bosqich yakunlangach uyg‘otiladi.
- `take_result`: yakunlangach natija kodi va yakunlanish bayroqlarini oladi.
- `abandon`: vazifa tashlab qo'yilganda yukni topshiradi; o'lchami 24 baytdan oshmasdan va tekislashi 8 baytdan katta bo'lmagan yuclar inline saqlanadi, qolganlari boxlanadi, faqat completion yetib kelgandagina drop qilinadi. `(darhol ajratilishi mumkin, park qilingan waker)` qaytadi, waker chaqiruvchiga ijaradan tashqarida drop qilish uchun topshiriladi.
- `abandon_keep_ctx`: yadro hali kontekst overlay strukturasini tutib turganda faqat holatni o'zgartiradi, yukni yozmaydi; xuddi shunday `(darhol ajratilishi mumkin, park qilingan waker)` qaytadi.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: holat, belgilar va generatsiya qiymatini o‘qiydi.
- `ctx_raw_ptr` / `raw_ctx_ptr`: kontekstning xom manzilini olish; `gen_raw` referent hosil qilmasdan generatsiya raqamini o'qiydi.

`SlotCtx` 32 baytli union, siljishi 0 slot manzili bilan ustma-ust tushadi. Yukni yozish, drop va platforma overlay ko'rinishi — barchasi `InFlightSlot` ichida amalga oshiriladi.

- `is_inline`: yuki inline saqlash mumkinligini aniqlaydi.

`SlotKey` `idx` va `r#gen`dan tashkil topgan, `encode` / `decode` 64 bitli so‘z va kalit orasida o‘giradi. `CompleteAction` `None`, `Wake` va `ReleaseSlot` qiymatlaridan iborat.

### Sahifalangan slab

`PagedSlab` har biri 64 ta jarayondagi slotga ega 4 KB sahifalar orqali boshqaradi, `SLOT_PER_PAGE` har bir sahifadagi slotlar soni, `Page` esa sahifa maketi turi bo‘lib, kompilyatsiya vaqtida uning hajmi 4096 bayt va tekislanishi 4096 ekanligi assert qilinadi.

- `new` / `with_min_keep_page`: jadval yaratadi va saqlab qolinadigan minimal sahifalar sonini belgilaydi.
- `alloc` / `free` / `free_take_waker`: yuklangan slotni ajratib kalitni qaytaradi yoki kalit bo'yicha ajratadi; bekor qilish yo'li `free_take_waker` orqali park qilingan wakerni qaytarib oladi, ijaradan tashqarida drop qiladi. Ajratilgandan keyin generatsiya wrap orqali siljiydi, slot doim bo'sh bitmap'ga qaytadi.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: kalit bo‘yicha xom ko‘rsatkich, ulashilgan yoki eksklyuziv ko‘rinishni oladi; eskirgan kalit `None` qaytaradi.
- `reclaim_idle`: monoton nanosekund soatini qabul qiladi, EWMA maqsadiga ko‘ra butunlay bo‘sh sahifalarni bo‘shatadi va ularning sonini qaytaradi.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: faol slotlar soni, faol sahifalar soni va yangi sahifa generatsiyasi boshlanish nuqtasi.

### Sahifalangan generatsiyali obyektlar slot jadvali

`PagedGenSlab<T>` `[MaybeUninit<T>; 64]` dan foydalanib, bitmap `occ`, `Page::drop` drop gvardi va iyerarxik bitmap `hole` (`BitDir`) orqali istalgan `T` obyektlarini boshqaradi, sahifa darajadagi to'plash orqali to'liq bo'sh sahifalarni avtomatik ajratadi.

- `new`: bo'sh jadval yaratadi.
- `insert` / `try_insert_with`: slot ajratib generatsiya himoya kaliti `SlabKey` ni hosil qiladi; ikkinchisi konstruksiya davrida oldindan belgilangan kalit bilan tashqi resursni bog'lashni qo'llab-quvvatlaydi, muvaffaqiyatsizlikda nol oqizish bilan qaytaradi.
- `remove` / `get` / `get_mut`: kalit bo'yicha generatsiyani tekshirib qiymatni chiqaradi yoki ijaraga oladi, eski generatsiya kaliti `None` qaytadi.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: EWMA sathi bo'yicha silliq talabdan oshgan to'liq bo'sh sahifalarni ajratadi, wrap qoidasi bo'yicha `gen_floor` ni siljitarak ABA ni oldini oladi, ikkinchisi qo'shimcha ravishda chaqiruvchiga qaytarilgan sahifa indekslarini habar beradi.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: faol qiymatlar ustidan yurish, hajm va pastki sahifalar sonini so'rov.

### Generatsiyali zich slot jadvali

`GenSlab<T>` indeks bo'yicha qiymatlarni zich joylashtiradi, bo'sh indekslar bo'sh slot o'ziga ulangadi, izlash faqat generatsiya yuqori chegarasini tekshirish va bitta holat solishtirishni o'z ichiga oladi.

- `new` / `with_gen` / `with_gen_max`: jadval yaratadi, yangi slotlar uchun generatsiya pastki chegarasini yoki wrap yuqori chegarasini belgilash mumkin; pastki chegara yoki yuqori chegara `1..=GEN_MAX` oralig'ida bo'lmasa, pastki chegara yuqoriga katta bo'lsa chaqirish nuqtasida panic, doimiy chaqirishda kompilyatsiya paytida xatolik.
- `insert` / `remove`: qiymatni kiriting va kalitni qaytaring, yoki kalit bo'yicha qiymatni qaytaring; kalit generatsiyasi mos kelmasa `remove` `None` qaytadi.
- `get` / `get_mut` / `contains`: kalit bo'yicha faol qiymatni aniqlaydi; muddati o'tgan kalit va jadvaldan tashqari indeks `None` qaytadi.
- `iter` / `iter_mut`: kalit bilan faol qiymatlar ustidan yurish.
- `len` / `is_empty` / `slot_cnt`: faol qiymatlar soni, bo'shligini tekshirish va ajratilgan slotlar soni.
- `reset` / `drain`: tozalab slot massivini ajratadi, har bir indeks uchun alohida keyingi generatsiyani yozadi (indeks bo'yicha olinadi, qayta qurilmagan oxiri o'sha indeks qayta qurilgunga qadar saqlanadi), reset oldidan hali faol bo'lgan kalitlar mos indeks birinchi marta qayta qurilganda bekor bo'ladi.

Generatsiya `GEN_MAX` ga yetib qayta 1 ga qaytadi, slotlar doim qayta ishlash mumkin, generatsiya tugash sababli oqizilmaydi.

### Tekis slot jadvali

`Slab<T>` `u32` indeks bo'yicha qiymatlarni zich joylashtiradi, bo'sh indekslar bo'sh slot o'ziga ulangadi; handle generatsiya olib yurmaydi, egalning o'z referent hisobi orqali qayta ishlash xavfsizligi ta'minlanadi.

- `new`: bo'sh jadval yaratadi.
- `insert` / `remove`: qiymatni bog'lab indeksni qaytadi yoki qiymatni qaytaradi; bekor indeks `None` qaytadi.
- `get` / `get_mut`: indeks bo'yicha faol qiymatni aniqlaydi.
- `clear`: barcha qiymatlarni ajratib slotlarni bo'sh ro'yxatga qaytaradi.
- `len` / `is_empty` / `slot_cnt`: faol qiymatlar soni, bo'shligini tekshirish va ajratilgan slotlar soni.

### Kechiktirilgan ishlar navbati

`DeferOwner` navbat elementiga qanday egalga tegishligini aniqlaydi: `Weak<T>` kuchli hisob nolga tushganda bekor bo'ladi, `Rc<T>` doim yashovchi, `()` egalni farqlamaydi degani; `is_alive` / `same_owner` qirqish va bo'shatish uchun ishlatiladi.

`DeferQueue<O, T>` `(egal, element)` ni saqlaydi, `Cell<bool>` orqali bo'sh bo'lmasligini aks ettiradi, bo'shligini tekshirish navbatni ijaraga olmaydi.

- `new`: ajratmasdan bo'sh navbat yaratadi.
- `push`: belgilangan egal uchun bitta element qo'shadi.
- `is_empty` / `len`: navbat bo'shmiligi va amaliy elementlar soni.
- `retain_other`: belgilangan egalga tegishli elementlarni tashlaydi, xuddi shu tredda boshqa sikllarga tegishli elementlarni saqlaydi, sikl yopilganda ishlatiladi.
- `drain_with`: navbatni to'liq olib, yashovchi egalga har bir element uchun callback'ni bajaradi; callback ichida yana `push` qilib bo'ladi, yangi elementlar keyingi davrga qoldiriladi.
- `take_all`: barcha elementlarni oladi (egalga bekor bo'lganlari ham).

### Zaif hook jadvali

`WeakHookList<T: ?Sized>` `Weak` orqali hooklarni ro'yxatdan o'tkazadi, `Weak<dyn Trait>` ni qo'llab-quvvatlaydi, egal umrini uzaytirmaydi; kuchli handle buferi turli davrlarda qayta ishlatiladi, faqat ro'yxat bo'sh va sig'imi `IDLE_CAP` (8) dan oshgandagina ajratiladi.

- `new`: ajratmasdan bo'sh jadval yaratadi.
- `register` / `register_rc`: mos ravishda `Weak<T>` yoki `&Rc<T>` dan ro'yxatdan o'tkaziladi.
- `is_empty` / `len`: ro'yxatdan o'tkazilgan son, bekor bo'lganlar bilan birga.
- `take_live` / `give_back`: faol ilgaklarni vaqtinchalik buferga ko‘taradi va ulardan foydalanish tugagach qaytarib beradi; qayta chaqiruv bu ikki bosqich orasida siklga xavfsiz ravishda qayta kirishi mumkin.
- `drain_with`: ichki ravishda ko‘tarish, bajarish va qaytarishni yakunlaydi; qayta chaqiruv davrida qayta kirishga yo‘l qo‘yilmaydi.
- `has_reclaim` (`T: ReclaimHook` talab etiladi): faol ilgaklardan biri hali ham qaytarib olinadigan xotirani ushlab turadi; bo‘shlik sikli uni qayta tiklashni davom ettirish yoki to‘xtatishni hal qilish uchun ishlatiladi.
- `has_idle_capacity` / `reclaim_idle`: `IDLE_CAP` bo‘yicha ortiqcha bufer hajmini bildirib, uni bo‘shatadi; `has_idle_capacity_with` va `reclaim_idle_with` maxsus chegara qiymatini qabul qiladi.
- `clear`: barcha ilgaklar va buferlarni tashlab tashlaydi.

### Tayyorlik kaliti

`ReadyKey` `idx` va `r#gen` dan tashkil topgan; `encode` / `decode` 64 bitli so‘z bilan kalit o‘rtasida almashtirishni amalga oshiradi va epoll ning `udata`, kqueue ning `udata` hamda tugatish kaliti bilan umumiy ABI hisoblanadi.

- `new`: uyasi indeksi va kodini qadoqlaydi.
- `encode` / `decode`: `u64` bilan kalit o‘rtasida almashtirishni amalga oshiradi; kod yuqori 32 bitda joylashtiriladi.
- `GEN_MAX`: kodning yuqori chegarasi (2³¹ − 1); chegaraga yetgach 1 ga qaytib topshiruvlarni davom ettiradi, uyalar esa foydalanishdan chiqarilmaydi.
- `READY_PER_SEG`: har bir segmentda 64 ta tayyorlik uyasasi mavjud; orqa qism uyalar massivini mustaqil ajratishda ishlatiladi.

`SignalTable` signallarga obuna bo‘lgan uyalar saqlaydi; `open` / `release` / `poll_next` / `clear_waker` barchasi 8 baytli `ReadyKey` dan foydalanadi; `release` bir martalik qidiruv orqali tekshiruvni yakunlab, bo‘shatadi; `poll_next` avval keshlangan signallarni, keyin xatoni topshiradi, oxirida esa uyg‘otuvchini ro‘yxatga olib, `Pending` ni qaytaradi.

## Ishlab chiqarish samaradorligini baholash tafsilotlari

${ ./bench/detail.md }
