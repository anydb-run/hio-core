# hio_slab

hio çalışma zamanının düşük bellekli temel katmanı; tek çekirdekli olay döngüsü için dahili bekleme zincirleri, sayfa yönetimli yürütmekte olan yuvalar, kenar arka uçlar arasında paylaşılan hazır anahtarlar ve sinyal abonelik yuva tablosu sağlar.

Tamamlanma tipi sistem çağrıları, dönmeden önce arabelleği ve platform yapısını elinde tutar, ancak görev daha önce iptal edilebilir; zamanlayıcı ayrıca uyandırıcıları ilk giren ilk çıkar sırasına göre boşaltmalı ve çekirdeğin yalnızca bir kez bildirdiği kenar olaylarını kullanıcı tarafında tutmalıdır. Bu yapıların tümü yalnızca bir çekirdeğe aittir, iş parçacıkları arasında paylaşılmaz.

## Performans değerlendirmesi

${ ./bench.md }

## Temel Özellikler

- Intrusive bekleme zinciri: `LinkNode` 16 bayt yer kaplar, önceki/sonraki işaretçiler ve sabit ofsetle konumlandırılır; bağlı liste öğeleri sahiplenmez, `DrainGuard` bir nöbetçi ile yeniden girişe güvenli FIFO boşaltma uygular, geri çağrılar nöbetçiden sonra kuyruğa eklemeye devam edebilir.
- In-flight yuva: `InFlightSlot` tam olarak 64 bayttır, `SlotCtx` 0 ofsetinde bulunur; platform kaplama yapısı yuva adresini doğrudan çekirdeğe verebilir.
- Sahipsiz yük: İptal sırasında boyutu 24 baytı ve hizalaması 8 baytı aşmayan yükler satır içi saklanır, diğer yükler kutuya konur; her ikisi de yalnızca tamamlanma geldiğinde serbest bırakılır ve yıkım hâlâ sahip çekirdekte gerçekleşir.
- Sayfa plakası: her sayfa 4 KB olup 64 yuva barındırır; `hio_trait::BitDir` ilk bit haritası kelimesini satır içine alır, boş sayfa ile boş yuvayı bulmak için her biri bir kez `trailing_zeros` kullanır.
- Uyarlanabilir geri kazanım: `PagedSlab::reclaim_idle`, aktif yuva sayısını tahmin etmek için `hio_trait::EwmaWatermark` kullanır; yalnızca maskesi tamamen dolu olan sayfaları serbest bırakır.
- ABA önleme: sayfa geri kazanılırken sarma kurallarına göre `gen_floor` ilerletilir; yeni sayfalar güncellenmiş koddan başlar, gecikmiş tamamlamalar yeniden kullanılan yuvalara denk gelmez.
- Nesil bazlı yoğun yuva tablosu: `GenSlab<T>`, değerleri yoğun biçimde depolamak için `entry_li` kullanır; boş dizinler bağlı liste olarak boş yuvaların kendisine bağlanır, `u64` yükü durumunda her yuva yalnızca 16 bayt kaplar; anahtarlarla O(1) çözülme. `iter` / `iter_mut` anahtarla yineleme yapar; kod en üst değere ulaştığında 1'e sarılır, yuvalar sonsuza kadar yeniden kullanılabilir; `reset` / `drain` her dizin için bağımsız bir sonraki nesil saklar, yeniden oluşturma sırasında eski anahtarlar geçersiz olur.
- Düz yuva tablosu: `Slab<T>`, adresleme için `u32` dizinleri kullanır, değerler ardışık olarak saklanır, boş dizinler boş yuvaların kendisine bağlı liste olarak bağlanır, ekleme en yakın boşluğu yeniden kullanır; tutamaklar kod taşımaz, mevcut referans sayımıyla korunan sahip tarafından kullanılır, kararlı durumda bellek tahsis etmez.
- Zayıf kanca tablosu: `WeakHookList<T>`, zayıf kancaları yeniden kullanılan güçlü tutamak arabelleğine yükseltir, kararlı döngüde bellek tahsis etmez; `take_live` / `give_back` geri çağırmaların ödünç alma işlemi dışında yürütülmesini sağlar, `has_reclaim` boş döngünün hâlâ uyandırma yapması gerekip gerekmediğini belirlemesine olanak tanır.
- Arabellek kurtarma koruyucusu: `RawGuard` ve tiplendirilmiş koruyucular `hio_trait` içinde yer alır; ayrıştırma veya açık onarım sırasında jetonu yeniden oluşturur; yuva tablosunun kendisi arabellek sözleşmesi uygulamasına bağlı değildir.
- Ertelenmiş iş kuyruğu: `DeferQueue<O, T>`, bu çekirdekteki yürütülecek öğeleri bir `RefCell` içinde saklar; tutamak döngü ödünç alındığında ayrıştırılırsa, serbest bırakma işi bir sonraki döngüye ertelenir; boşaltma önce kuyruğun tamamını alır, geri çağırma işlevi kuyruğa yeniden girebilir.
- Hazır anahtarı: `ReadyKey`, yuva dizini ile kodu bir 64 bitlik kelimeye sıkıştırır; `encode` / `decode`, epoll `udata`, kqueue `udata` ve tamamlama anahtarları tarafından paylaşılan bir ABI'dir; `GEN_MAX` ve `READY_PER_SEG`, kod üst sınırını ve her segmentteki yuva sayısını sabitler.
- Sinyal yuva tablosu: `SignalTable`, yuvaları yeniden kullanmak için 8 baytlık `ReadyKey` kullanır, sinyal türüne göre bu çekirdeğin arm sayımını tutar ve gönderilecek sinyalleri, hataları ve uyandırıcıları önbelleğe alır; serbest bırakma yalnızca tek bir arama gerektirir.
- Taşınabilir temel: `#![no_std]` + `alloc` ile derlenir; `hio_trait` dışında hiçbir kilit, atomik veya çekirdekler arası paylaşım türü içermez; yalnızca Unix ve Windows platform tahsisatı ve sanal bellek taahhüdü kullanır, işletim sistemi olmayan hedefler genel tahsisatçıya geri döner.
- Sayfalama nesil nesne yuva tablosu: `PagedGenSlab<T>`, herhangi bir `T` değerini depolamak için `[MaybeUninit<T>; 64]`, 64 bit kullanım bit haritası `occ` ve katmanlı bit haritası `hole` (`BitDir`) kullanır, böylece `Option<T>` ayrım maliyetinden kaçınır; `reclaim_idle`, `PagedSlab` ile aynı EWMA su seviyesini paylaşır, ani yüklenmelerden sonra sayfaları hemen açıp kapatmak yerine korur.
- Derleme zamanı düzeni: Kritik yapıların bayt boyutları ve hizalamaları `assert_size!` ve `assert_align!` ile sabitlenir.

## Özellik kapıları

- `std` (varsayılan): yalnızca `hio_trait/std`'i şeffaf biçimde aktarır, ana yapılandırmanın davranışı değişmez.
- Varsayılan özellikler kapatıldıktan sonra, crate `#![no_std]` + `alloc` ile derlenir ve `target_os = "none"` üzerinde yeniden kullanılabilir; platform sanal bellek taahhüdü genel tahsisatçıya düşer.

## Dosya Düzeni

- `src/lib.rs`: Modül dışa aktarımları; herkese açık türler crate kökünden içe aktarılır.
- `src/list.rs`: `LinkNode`, `IntrusiveList` ve `DrainGuard`.
- `src/slot.rs`: 64 baytlık `InFlightSlot`, nesil anahtarı ve sahipsiz yük bağlamı.
- `src/paged.rs`: 4KB sayfalar, iki seviyeli bit haritaları ve sayfa düzeyinde geri kazanım.
- `src/paged_gen.rs`: 64 yuvalı `[MaybeUninit<T>; 64]` sayfalama nesil yuva tablosu `PagedGenSlab<T>` ve `SlabKey`.
- `src/gen_slab.rs`: nesil bazlı yoğun yuva tablosu `GenSlab<T>`.
- `src/slab.rs`: `u32` dizin adreslemeli düz yuva tablosu `Slab<T>`.
- `src/defer.rs`: bu çekirdekteki ertelenmiş iş kuyruğu `DeferQueue` ve sahip belirleyici `DeferOwner`.
- `src/weak_hook.rs`: zayıf kanca tablosu `WeakHookList` ve boş kapasite eşiği `IDLE_CAP`.
- `src/ready_key.rs`: `ReadyKey`, `GEN_MAX` ve `READY_PER_SEG`.
- `src/signal.rs`: sinyal abonelik yuva tablosu `SignalTable` ve anket sonucu `SignalPoll`.
- `src/waker.rs`: tek yuvalı uyandırıcı `WakerSlot`; yığın üzerindeki bekleme düğümlerinin ödünç alma işlemi dışında uyandırıcıyı değiştirmesi ve geri alması için tamamen güvenli `Cell<Option<Waker>>` kullanır.
- `src/weak_hook.rs`: `WeakHookList<T>` zayıf kanca kayıt defteri; kesme, boşaltma ve boş kapasite geri kazanımını destekler.
- `examples/slab_basic.rs`: Tam çalıştırılabilir örnek.

## Kullanım ve Arayüz

```rust
//! `hio_slab`'ın temel bileşenlerinin gösterimi: dahili bekleme zincirleri ve sayfalı yürütmekte olan yuvalar.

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

/// 24 bayttan büyük yükler için satır içi yetim üst sınırı ve `Rc` aracılığıyla `!Send` yapılması.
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

/// Sabit bir ofsette bağlantı düğümünü satır içine alan bekleyici.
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

// GÜVENLİK: `Waiter`'ın tüm yaşam döngüsü boyunca `node` bu bayt ofsetinde kalır,
// ayrıca her bağlanmış bekleyici, hareket etmeyecek şekilde sabit bir `Box` içine konulur.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Dahili zincir: sabit bekleyiciler sondan kuyruğa eklenir, koruyucu ilk giren ilk çıkar sırasına göre boşaltır,
  // ayrıştırma sırasında siperliği zincirden çıkarır.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // GÜVENLİK: kutulanmış bekleyiciler tüm boşaltma işlemi boyunca sabit kalır,
    // ve bu zincire yalnızca bir kez bağlanır.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // GÜVENLİK: siperlik, koruyucu hayattayken sabit kalır, başlangıçta bağlı değildir,
  // ayrıca koruyucu ayrıştırılırken zincir ödünç alınmaz.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // GÜVENLİK: çıkarılan bekleyici hâlâ `waiter_li` tarafından tutulur, yaşam döngüsü döngüden daha uzundur,
    // ve bu da onu sabit tutar.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // Yürütmekte olan yuvalar: bağımsız yuva `arm`'ı gösterir; sayfalama yuva tablosu nesil korumalı anahtarlar dağıtır,
  // ve tamamen boş olan sayfaları geri kazanır.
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

  // Atılan future, satır içi arabellekten daha büyük bir yük teslim eder. Yuva bunu kutulara koyar,
  // yalnızca çekirdek tamamlanma bildirimi geldiğinde serbest bırakır.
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

Komplet örneği için [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs) dosyasına bakın.

## Arayüz

### Intrusive Bağlı Liste

`LinkTarget`, gömülü `LinkNode`'un bayt ofseti olan `NODE_OFFSET` değerini belirtir; bir değer listeye girdikten sonra sabit adresini korumalıdır; gösterimde bu, `Box` ile pin kullanılarak yapılır.

`IntrusiveList<T>` öğelere sahip değildir; yalnızca düğüm işaretçilerini değiştirir.

- `new` / `is_empty`: Boş liste oluşturma ve boş olup olmadığını sorgulama.
- `push_back` / `push_front`: Sona veya başa bağlar; çağıran taraf hedefin sabit olduğunu ve başka bir listeye bağlı olmadığını garanti eder.
- `peek_front`: Zincirin başındaki hedefi okur ancak zincirden çıkarmaz.
- `pop_front` / `pop_back`: Hedefi listeden çıkarır ve döndürür.
- `remove`: Belirtilen hedefi sabit zamanda listeden çıkarır; hedef listede değilse `false` döndürür.
- `detach_all`: Tüm zinciri sabit zamanda alır ve özgün listeyi boşaltır.

`DrainGuard::new` liste sonuna bir nöbetçi ekler, `pop_next` nöbetçiden önceki öğeleri sırayla döndürür; guard yok edildiğinde nöbetçiyi listeden çıkarır. Boşaltma sırasında geri çağrılar yalnızca `push_back` veya `remove` yapabilir; yeni öğeler nöbetçinin arkasına düşer ve bu turu uzatmaz.

### In-Flight Yuvalar

`SlotState`: `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` ve `OrphanNotif`.

`InFlightSlot` sabit 64 bayttır; durum ve sahipsiz işareti aynı bayta sıkıştırılır.

- `new`: Belirtilen nesil numarasına sahip boş yuva oluşturur.
- `arm`: Yuva boş durumdan `Submitted` durumuna geçer; işlem türünü ve yardımcı işareti kaydeder.
- `register_waker` / `complete` / `complete_notif`: Uyandırıcıyı kaydeder, tamamlamayı uygular; iki aşamalı işlem önce `PendingNotif` durumuna girer, ikinci aşama tamamlanınca uyandırır.
- `take_result`: Tamamlandıktan sonra sonuç kodunu ve tamamlanma işaretini alır.
- `abandon`: Görev atıldığında yükü devralır; boyutu 24 baytı geçmeyen ve hizalaması 8 baytı aşmayan yükler satır içi saklanır, geri kalanı kutulanır ve yalnızca tamamlanma bildirimi geldiğinde imha edilir. `(hemen serbest bırakılabilir mi, durdurulmuş uyanıcı)` döndürür; uyanıcı, çağırana borçlanma süresi dolmadan önce imha edilmek üzere iade edilir.
- `abandon_keep_ctx`: Çekirdek hâlâ bağlamın üzerine yazılan yapısını tutuyorsa yalnızca durumu değiştirir, yüke yazmaz; aynı şekilde `(hemen serbest bırakılabilir mi, durdurulmuş uyanıcı)` döndürür.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: Durumu, işaretleri ve nesil numarasını okur.
- `ctx_raw_ptr` / `raw_ctx_ptr`: Bağlamın ham adresini alır; `gen_raw` ise referans oluşturmadan kodu okur.

`SlotCtx` 32 baytlık bir birleşiktir ve 0. ofseti yuva adresiyle çakışır. Yükün yazılması, imha edilmesi ve platformun üzerine yazılan görünümü tamamen `InFlightSlot` tarafından yönetilir.

- `is_inline`: Yükün satır içi saklanıp saklanamayacağını belirler.

`SlotKey`, `idx` ve `r#gen`'den oluşur; `encode` / `decode` 64 bitlik sözcük ile anahtar arasında dönüşüm yapar. `CompleteAction` değerleri `None`, `Wake` ve `ReleaseSlot`'tur.

### Sayfalama Panosu

`PagedSlab`, 4KB'lık sayfalar hâlinde 64 in-flight yuvayı yönetir; `SLOT_PER_PAGE` sayfa başına yuva sayısıdır, `Page` sayfa düzeni türüdür ve derleme zamanı doğrulamasıyla 4096 bayt boyutunda ve 4096 hizalı olduğu doğrulanır.

- `new` / `with_min_keep_page`: Tabloyu oluşturur ve en az saklanacak sayfa sayısını ayarlar.
- `alloc` / `free` / `free_take_waker`: Yüklü bir yuvayı tahsis edip anahtarını döndürür veya anahtara göre serbest bırakır; iptal yolunda `free_take_waker` ile durdurulmuş uyanıcı geri alınır ve borçlanma süresi dolmadan önce imha edilir. Serbest bırakıldıktan sonra kod döngüsel olarak ilerler ve yuva her zaman boş bit haritasına geri döner.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: Anahtarla ham işaretçi, paylaşılan görünüm veya özel görünüm alır; süresi geçmiş anahtar `None` döndürür.
- `reclaim_idle`: Monoton nanasaniye saatini alır, EWMA hedefine göre tamamen boş sayfaları serbest bırakır ve sayfa sayısını döndürür.
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`: Aktif yuva sayısı, aktif sayfa sayısı ve yeni sayfa kodunun başlangıç değeri.

### Sayfalanmış nesil nesne yuva tablosu

`PagedGenSlab<T>`, `[MaybeUninit<T>; 64]` yapısını `occ` bit haritası, `Page::drop` imha koruması ve hiyerarşik bit haritası `hole` (`BitDir`) ile birlikte kullanarak herhangi bir `T` nesnesini yönetir; sayfa düzeyinde geri kazanım sırasında tamamen boş sayfaları otomatik olarak serbest bırakır.

- `new`: Boş bir tablo oluşturur.
- `insert` / `try_insert_with`: Bir yuva tahsis edip nesil koruma anahtarı `SlabKey` oluşturur; ikincisi, oluşturma sırasında önceden belirlenmiş bir anahtara göre harici kaynakları bağlamayı ve hata durumunda sıfır kayıpla geri almayı destekler.
- `remove` / `get` / `get_mut`: Anahtara göre nesli doğruladıktan sonra değeri kaldırır veya borçlanır; eski nesil anahtarı `None` döndürür.
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`: EWMA su seviyesine göre, pürüzsüzleştirilmiş talebi aşan tamamen boş sayfaları serbest bırakır; döngüsel ilerleme kuralına göre `gen_floor` değerini artırarak ABA sorununu önler. İkincisi ayrıca, iade edilen sayfanın dizinini çağırana bildirir.
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`: Aktif değerleri dolaşır, boyutu ve alttaki sayfa sayısını sorgular.

### Nesillere ayrılmış yoğun yuva tablosu

`GenSlab<T>`, değerleri dizine göre yoğun bir şekilde saklar; boş dizinler boş yuvaların kendisine bağlanır ve arama yalnızca bir kez kod üst sınırı kontrolü ile bir kez durum karşılaştırması yapar.

- `new` / `with_gen` / `with_gen_max`: Bir tablo oluşturur; yeni yuvaların nesil alt sınırını veya döngüsel üst sınırını ayarlayabilir. Alt veya üst sınır `1..=GEN_MAX` aralığında değilse ya da alt sınır üst sınırdan büyükse çağırma noktasında panic olur; sabit çağrılar derleme zamanında hata verir.
- `insert` / `remove`: Değeri ve anahtarı ekler veya anahtara göre değeri geri alır; anahtarın kodu eşleşmezse `remove` `None` döndürür.
- `get` / `get_mut` / `contains`: Anahtara göre aktif değeri çözer; süresi dolmuş anahtarlar ve tablo dışı dizinler `None` döndürür.
- `iter` / `iter_mut`: Aktif değerleri anahtarlarıyla birlikte dolaşır.
- `len` / `is_empty` / `slot_cnt`: Aktif değer sayısını, boş olup olmadığını ve tahsis edilmiş yuva sayısını döndürür.
- `reset` / `drain`: Yuva dizisini temizleyip serbest bırakır; aynı zamanda her dizin için bağımsız bir sonraki nesli kaydeder (dizine göre kullanılır, yeniden oluşturulmamış kuyruk kısmı o dizin yeniden oluşturulana kadar korunur). Sıfırlamadan önce hâlâ geçerli olan anahtarlar, ilgili dizin ilk yeniden oluşturulduğunda geçersiz hale gelir.

Kod `GEN_MAX` değerine ulaştıktan sonra 1'e döngüsel olarak geri döner; yuvalar her zaman yeniden kullanılabilir ve nesil tükenmesi nedeniyle sızıntı olmaz.

### Düz yuva tablosu

`Slab<T>`, değerleri `u32` dizinine göre yoğun bir şekilde saklar; boş dizinler boş yuvaların kendisine bağlanır. Tutamaklar kod taşımaz; yeniden kullanım güvenliği, sahibinin kendi referans sayımıyla sağlanır.

- `new`: Boş bir tablo oluşturur.
- `insert` / `remove`: Değeri bağlayıp dizinini döndürür veya anahtara göre değeri geri alır; geçersiz dizinler `None` döndürür.
- `get` / `get_mut`: Dizine göre aktif değeri çözer.
- `clear`: Tüm değerleri serbest bırakır ve yuvaları boş tabloya geri verir.
- `len` / `is_empty` / `slot_cnt`: Aktif değer sayısını, boş olup olmadığını ve tahsis edilmiş yuva sayısını döndürür.

### Ertelenmiş iş kuyruğu

`DeferOwner`, kuyruk öğesinin hangi sahibe ait olduğunu belirler: `Weak<T>` güçlü referans sayısı sıfırlandığında geçersiz olur, `Rc<T>` ise her zaman canlıdır; `()` sahip ayrımı yapılmadığını belirtir. `is_alive` / `same_owner` silme ve boşaltma işlemlerinde kullanılır.

`DeferQueue<O, T>`, `(sahip, öğe)` çiftlerini saklar; boş olmama durumunu bir `Cell<bool>` ile yansıtır ve boş olup olmadığını kontrol ederken kuyruğu ödünç almaz.

- `new`: Tahsis yapmayan boş bir kuyruk oluşturur.
- `push`: Belirtilen sahibe bir öğe ekler.
- `is_empty` / `len`: Kuyruğun boş olup olmadığını ve gerçek öğe sayısını döndürür.
- `retain_other`: Belirtilen sahibe ait öğeleri atar, aynı iş parçacığındaki diğer döngülere ait öğeleri korur; döngü kapatılırken kullanılır.
- `drain_with`: Kuyruğu tamamen alır ve canlı sahiplere ait öğeler üzerinde tek tek geri çağırma işlevi çalıştırır; geri çağırma içinde yeniden `push` yapılabilir ve yeni öğeler bir sonraki turda işlenir.
- `take_all`: Tüm öğeleri (sahibinin geçersiz olduğu öğeler dahil) alır.

### Zayıf kanca tablosu

`WeakHookList<T: ?Sized>`, `Weak` aracılığıyla kancaları kaydeder, `Weak<dyn Trait>` desteği sunar ve sahibinin yaşam süresini uzatmaz; güçlü tutamak arabelleği turlar arası yeniden kullanılır ve yalnızca liste boşken ve kapasite `IDLE_CAP` (8) değerini aştığında serbest bırakılır.

- `new`: Tahsis yapmayan boş bir tablo oluşturur.
- `register` / `register_rc`: Sırasıyla `Weak<T>` veya `&Rc<T>` üzerinden kayıt yapar.
- `is_empty` / `len`: Geçersiz öğeler de dahil olmak üzere kayıtlı öğe sayısını döndürür.
- `take_live` / `give_back`: Canlı kancaları geçici arabelleğe yükseltir ve ödünç alma sona erdiğinde geri verir; geri çağırma, bu iki adım arasında döngüye güvenli bir şekilde yeniden girebilir.
- `drain_with`: Yükseltme, yürütme ve geri verme işlemlerini dahili olarak tamamlar; geri çağırma sırasında yeniden giriş yapılamaz.
- `has_reclaim` (`T: ReclaimHook` gerektirir): Herhangi bir canlı kancanın hâlâ geri kazanılabilir bellek tutup tutmadığını belirtir; boşta kalma döngüsü, geri kazanım işlemlerine devam edilip edilmeyeceğine bu bilgiye göre karar verir.
- `has_idle_capacity` / `reclaim_idle`: `IDLE_CAP` değerine göre fazla arabellek kapasitesini bildirir ve serbest bırakır; `has_idle_capacity_with` ve `reclaim_idle_with` özel eşik değerlerini kabul eder.
- `clear`: Tüm kancaları ve arabellekleri atar.

### Hazır anahtarlar

`ReadyKey`, `idx` ve `r#gen` bileşenlerinden oluşur. `encode` / `decode`, 64 bitlik bir kelime ile anahtar arasında dönüşüm yapar ve epoll'un `udata`sı, kqueue'un `udata`sı ile tamamlama anahtarları arasında paylaşılan bir ABI'dir.

- `new`: Yuva indeksini ve kodu paketler.
- `encode` / `decode`: `u64` ile anahtar arasında dönüşüm yapar; kod üst 32 bite yerleştirilir.
- `GEN_MAX`: Kodun üst sınırı (2³¹ − 1); bu değere ulaşıldığında 1'e sıfırlanarak teslimata devam edilir, yuvalar hizmet dışı bırakılmaz.
- `READY_PER_SEG`: Her segmentte 64 hazır yuva bulunur; arka uç, yuva dizilerini kendi başına tahsis ederken bu değeri kullanır.

`SignalTable`, sinyal abonelik yuvalarını saklar. `open` / `release` / `poll_next` / `clear_waker` işlemlerinin tümü 8 baytlık `ReadyKey` kullanır. `release`, tek bir arama ile doğrulama ve serbest bırakma işlemlerini tamamlar. `poll_next` ise önce önbellekteki sinyalleri, ardından hataları teslim eder; son olarak uyandırıcıyı kaydeder ve `Pending` döndürür.

## Performans değerlendirme detayları

${ ./bench/detail.md }
