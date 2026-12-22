[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio runtimeining sof shartnoma qatlami: bufer topshirish, scatter-gather, datagramma batch qayta ishlash, apparat topologiyasi, yadrolararo uyg'otish, shuningdek platforma, protokol va fayl drayver interfeyslarini qamrab oladi.

Tugallanishga asoslangan tizim chaqiruvlari yo'lda bo'lganda ham buferni ushlab turishi kerak, shuning uchun `IoBuf` buferni egasi tokeni va yadro talab qiladigan manzil, uzunlikka ajratadi; chaqiruv qaytgach, bufer token orqali tiklanadi.

Bir xil joylashuvdagi token asl heap buferini bevosita qayta yozadi, ajratish va tiklash qo'shimcha xotira ajratmaydi; token joylashuvi farq qilganda alohida token jadvali ishlatiladi va unwind paytida allaqachon ajratilgan elementlar tiklanadi.

## Asosiy xususiyatlar

- Tashqi bog'liqliklarsiz: faqat standart kutubxona, xatolar va diagnostika qo'lda yozilgan, yuqori qatlamga shaffof uzatish uchun.
- Bitta buferda qo'shimcha ajratish yo'q: `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` va moslashtirilgan qat'iy uzunlikdagi freymlarni ajratish faqat egalikni topshiradi.
- Konteynerni joyida qayta yozish: `Vec<B>` va `Box<[B]>` token va elementlar bir xil joylashuvda bo'lganda asl heap buferini bevosita qayta yozadi, faqat boshqa joylashuvda alohida token jadvali ajratiladi; ajratish paytida panic unwind yuz bersa, hosil bo'lgan tokenlar tiklanadi, elementlar oqib ketmaydi.
- Platforma tarmoqlanishisiz: hech qanday platforma shartli kompilyatsiyasi yo'q, probing, CPU pinning va uyg'otish har bir tizim backend'i tomonidan amalga oshiriladi.
- Yagona yo'l eksporti: barcha ommaviy turlar crate ildizidan bevosita import qilinadi, masalan `hio_trait::UdpBatch`.
- Kompilyatsiya vaqtidagi joylashuv tasdiqlari: `assert_size!` va `assert_align!` asosiy tuzilmalarning bayt hajmi va tekislanishini qatiy belgilash uchun ishlatiladi.

## Foydalanish va interfeys

```rust
use std::slice::from_raw_parts;

use hio_trait::{IoBuf, IoSliceRaw, IoVecBuf};

fn main() {
  // Read side: the kernel gets the address, the token keeps the owner alive.
  let text = String::from("hello");
  let (raw, head, len) = text.into_raw();
  // SAFETY: `head` covers `len` initialized bytes owned by `raw`.
  let seen = unsafe { from_raw_parts(head, len) };
  assert_eq!(seen, b"hello");
  // SAFETY: `raw` came from the matching `into_raw` call on a `String`.
  let text = unsafe { <String as IoBuf>::from_raw(raw) };
  assert_eq!(text, "hello");

  // Scatter/gather: one table entry per buffer, tokens stay on the stack.
  let buf_li = [b"GET ".to_vec(), b"/index HTTP/1.1\r\n\r\n".to_vec()];
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: every entry stays valid while `raw` owns the element allocations.
  let first = unsafe { from_raw_parts(dst_li[0].ptr, dst_li[0].len) };
  assert_eq!(first, b"GET ");
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let _buf_li = unsafe { <[Vec<u8>; 2] as IoVecBuf>::from_raw(raw) };
}
```

To'liq namoyishni [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs) da ko'ring.

## Interfeys

Bufer, scatter-gather va batch traitlari `unsafe`: implementator manzilning qarz olish davrida barqaror bo'lishini va token ajratilgan xotira egaligini to'liq ushlab turishini kafolatlashi kerak.

### Bufer topshirish

`IoBuf` faqat o'qish uchun bufer.

- `as_init`: initsializatsiya qilingan prefiks.
- `buf_ptr` / `buf_len` / `is_empty`: prefiksning manzili, uzunligi va bo'shligini aniqlash.
- `into_raw`: egasi tokeni, manzil va uzunlikka ajratadi.
- `from_raw`: token orqali buferni tiklaydi va o'qish hamda yozish ikki ajratish yo'lida hosil bo'lgan tokenlarni ham qabul qiladi.

`IoBufMut` yoziladigan bufer, `IoBuf` va `SetLen` dan meros oladi.

- `as_uninit`: butun sig'imning initsializatsiya qilinmagan ko'rinishi.
- `buf_mut_ptr` / `buf_cap`: yoziladigan manzil va umumiy sig'im.
- `into_raw_mut`: token, yoziladigan manzil va butun sig'imga ajratadi.

`SetLen` ko'rinadigan initsializatsiya qilingan uzunlikni sozlaydi.

- `set_len`: yangi uzunlik sig'imdan oshmasligi kerak, uning ostidagi baytlar allaqachon initsializatsiya qilingan bo'lishi shart; qolgan sig'imi bo'lmagan bufer butun ko'rinishini saqlab qoladi.

`IoBuf` `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` va `&'static str` uchun amalga oshirilgan; `IoBufMut` va `SetLen` faqat birinchi uchta uchun amalga oshirilgan.

### Scatter-gather

`IoSliceRaw` va `IoSliceMutRaw` `iovec` ga mos `#[repr(C)]` yozuvlari bo'lib, har biri bo'sh yozuv konstantasi `EMPTY` ni taqdim etadi; `WSABUF` joylashuvi boshqacha, maydonma-maydon konvertatsiya qilish kerak.

`IoVecBuf` faqat o'qish uchun bufer vektori.

- `vec_len` / `total_len`: elementlar soni va initsializatsiya qilingan uzunliklar yig'indisi.
- `into_raw_vec`: `min(vec_len, dst_li.len())` ta yozuv yozadi va yozilganlar sonini qaytaradi.
- `from_raw`: token orqali konteynerni tiklaydi.

`IoVecBufMut` yoziladigan bufer vektori.

- `vec_len` / `total_cap`: elementlar soni va sig'imlar yig'indisi.
- `into_raw_mut_vec`: `min(vec_len, dst_li.len())` ta yoziladigan yozuvni yozadi.
- `from_raw`: token orqali konteynerni tiklaydi.
- `set_vec_len`: umumiy uzunlikni tartib bo'yicha taqsimlaydi, keyingi elementlarni nolga tenglashtiradi.

`[B; N]` tokenni stack'da joylashtiradi; `Vec<B>` va `Box<[B]>` token va elementlar bir xil joylashuvda bo'lganda joyida qayta yozadi, faqat boshqa joylashuvda alohida token jadvali yaratadi.

### Datagramma batch qayta ishlash

`UdpBatch` bir chaqiruvda yuboriladigan datagrammalar to'plami.

- `batch_len` / `batch_cap`: joriy datagrammalar soni va maksimal slotlar soni.
- `into_raw_batch`: yuk yozuvlari va maqsad manzillarini bir vaqtda yozadi, yozilganlar soni `batch_len`, yuk jadvali va manzil jadvali uchligining eng kichigidan olinadi.
- `from_raw_batch`: token orqali to'plamni tiklaydi.

`UdpBatchMut` bir chaqiruvda qabul qilinadigan datagrammalar to'plami.

- `batch_len` / `batch_cap`: slotlar soni va maksimal slotlar soni.
- `into_raw_mut_batch`: yoziladigan yuk yozuvlarini yozadi.
- `from_raw_mut_batch`: token orqali to'plamni tiklaydi.
- `set_batch_len`: metama'lumotlarni tartib bo'yicha qo'llaydi, xabar qilinmagan dumdagi slotlarni nolga tenglashtiradi, `batch_len` ni o'zgartirmaydi.

`UdpPktMeta` bitta datagrammaning tugatish metama'lumotlari.

- `addr`: qabul qilishda manba manzil yoki yuborishda maqsad manzil.
- `len`: yuk uzunligi.
- `gso_seg`: qabul tomonining offloading hisoboti bergan segmentning baytlardagi hajmi, segmentlar soni emas.
- `ecn`: datagrammaning aniq tirbandlik xabardorligi (ECN) biti.

### Apparat topologiyasi va CPU pinning

`Topology` jarayon uchun mavjud mantiqiy yadrolarni tavsiflaydi va joylashtirish strategiyasi bo'yicha pinning maqsadlarini tanlaydi.

- `probe`: mahalliy topologiyani tekshiradi.
- `allowed_cpu_li`: jarayon ishlashi mumkin bo'lgan yadrolar qism to'plami, konteynerning `cpuset` va `taskset` cheklovlarini aks ettiradi.
- `select_core_li`: `Placement` bo'yicha ko'pi bilan `cnt` ta yadro tanlaydi; `cnt` 0 bo'lsa yoki mavjudlar to'plami bo'sh bo'lsa bo'sh ro'yxat qaytaradi.
- `pin_current` / `pin_verify`: joriy oqimni ko'rsatilgan yadroga bog'laydi va qayta o'qib tekshiradi.

`Placement` standart bo'yicha `PerfCoreFirst`: avval barcha unumdor yadrolarning asosiy oqimlarini, keyin energiya tejamkor yadrolarning asosiy oqimlarini oladi, oxirida ikkala turdagi yadrolarning giperoqim aka-ukalarini to'ldiradi; `Autoulus`?

`CpuInfo` `id`, `kind` (`Perf` / `Eff`), `numa` va `smt_group` ni yozadi; bir fizik yadroning oqimlari `smt_group` ni bo'lishadi. `CoreId` va `NumaId` mos identifikator turlari.

### Yadrolararo uyg'otish va destruktor chiptalari

Har bir yadro o'zining `!Send` vazifa holatini eksklyuziv egallaydi, boshqa yadro va tashqi oqimlar uni bo'shata olmaydi. `DropTicket` faqat ko'rsatkich va uning bo'shatish funksiyasini yaratilgan yadroga qaytaradi, bu yadro oqimi tomonidan bajariladi.

- `RemoteWake`: `wake` maqsad yadro hodisalar tsiklini to'xtatadi; `wake_from_core` standart bo'yicha `wake` ga uzatadi, backend to'g'ridan-to'g'ri yuborish yo'lini ixtisoslashtirishi mumkin.
- `DropReturn::send_ticket`: ishlab chiqaruvchi chiptani maqsad yadroga qaytaradi; muvaffaqiyatsiz bo'lsa chiptani qaytarib oladi, qayta urinishi yoki egasi yadro erishimli bo'lgunga qadar qoldirib, keyin bo'shatishi mumkin.
- `WakeSink`: maqsad yadro tomonidagi chipta navbati, `drop_return` ishlab chiqaruvchi tutqichini oladi, `drain_ticket_li` har birini bajarib, sonini qaytaradi, `has_pending` asosiy tsiklga chiqarish kerakmi-yo'qmi aniqlash uchun xizmat qiladi; yopilma chiptani bajarishi yoki ushlab turishi shart, tashlab yuborilsa u qo'riqlayotgan ajratilgan xotirani oqizib yuboradi.
- `DropTicket`: xavfli `new` ko'rsatkich va bo'shatish funksiyasini o'raydi, `exec_on_owner` egasi yadroda bajaradi; na `Copy` na `Drop`, bir xil chiptani ikki marta bajarib bo'lmaydi, tashlab yuborish aniq oqim (leak) hisoblanadi, noto'g'ri oqimda jimgina bo'shatish emas.

### Platforma va umumiy tarmoq

`Platform` backend'ni bir marta tanlaydi, `Topo`, `Wake` va `Driver` ni bog'laydi.

- `probe_topo`: apparat topologiyasini tekshiradi.
- `new_driver`: `DriverCfg` bo'yicha hodisalar tsikli drayveri va uyg'otish tutqichini yaratadi, drayver `Rc` sifatida qaytariladi va uni yaratgan oqimda qoladi.

`IoDriver` bir yadroli oqim tomonidan boshqariladi.

- `flush_submit`: navbatga qo'yilgan amallarni yuboradi, yadroga topshirilganlar sonini qaytaradi; har bir turda qancha yuborilishini `submit_all` belgilaydi.
- `submit_wait`: avval yuboradi, keyin tugashini kutadi, `None` tugash, uyg'otish yoki signalgacha kutadi, `Some` kutish vaqtini cheklaydi.
- `reclaim_idle`: bo'sh vaqtda qayta yig'ib olish hooki, taxminan sekundiga bir marta, standart bo'yicha bo'sh implementatsiya.
- `local_wake`: ushbu tsiklning uyg'otish tutqichini oladi.

`DriverCfg` halqa sig'imini tavsiflaydi, backend'lar orasida umumiy.

- Standart bo'yicha `sq_cap` 256, `cq_mult` 2, `fixed_fd_cap` 0, `submit_all` `true`.
- `cq_mult` tugatish navbatining yuborish navbatiga nisbatan ko'paytmasi, 1 dan katta bo'lsa tsikl band vaqtda kelgan tugatishlarni yutib olishi mumkin.
- `fixed_fd_cap` 0 bo'lsa deskriptorlarning qat'iy ro'yxatga olinishi o'chadi, backend har bir amalda deskriptorni alohida yuborishga qaytadi.
- `submit_all` rost bo'lsa har bir turda navbatdagi barcha amallar yuboriladi, aks holda partiyalab yuboriladi.

`NetDriver` `IoDriver` dan yuqorida faqat tutqich va buferlar hovuzini kelishib beradi.

- Bog'liq turlar: oqimlar orasida ko'chiriladigan `UnboundSock`, drayver egallagan `Sock` va `BufPool`, hovuzdan olingan `ManagedBuf`.
- `sock_open` / `sock_adopt`: birinchisi drayver joylashgan oqimda ro'yxatga olinmagan tutqichni ochadi va sozlaydi, qaytarilgan `UnboundSock` oqimlar orasida ko'chiriladi; ikkinchisi maqsad yadro oqimida o'z ardiga oladi, har bir tutqich faqat bir marta o'z ardiga olinadi.
- `sock_from_std_tcp` / `sock_from_std_udp`: allaqachon ulangan yoki bog'langan standart kutubxona tutqichini o'z ardiga oladi, deskriptorni qayta ochmaydi.
- `buf_pool_new`: `buf_cap` ta, har biri `buf_len` baytli buferlar hovuzini yaratadi.
- `sock_close`: tutqichni yopadi va yadro deskriptorni bo'shatgandan keyin tugaydi.
- `sock_drop`: sinxron destruksiya shartnomasi, standart holatda taniqlikni to'g'ridan-to'g'ri tashlab yuboradi. Yuqori qavat destruksiyasi uni chaqiruvchi threadda nol taqsimot bilan chiqarish orqali amalga oshiradi, vazifalarni navbatga qo'shmaydi va hodisalar siklining ishlashini talab qilmaydi; backend ro'yxat asosini yoki tayyor slotni darhol qaytarish uchun yozib chiqishi mumkin.

`Domain` `V4` / `V6`, `from_addr` manzildan oilani oladi. `SockType` `Stream` / `Dgram`. `SockCfg` ochishdagi variantlarni tavsiflaydi: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` va `v6_only`, standart bo'yicha hammasi o'chiq yoki `None`, tizim hal qiladi.

### Ortogonal protokollar va fayl drayverlari

`TcpDriver` `NetDriver` dan yuqorida bayt oqimi amallarini taqdim etadi.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: ro'yxatga olinmagan tutqich va qarshi tomon manzilini qaytaradi, tutqichni keyinroq `sock_adopt` o'z ardiga oladi.
- `tcp_connect` / `tcp_connect_with`: ikkinchisi handshake ichida birinchi yuk segmentini olib yurishi mumkin, olib yura olmaydigan backend ulanish tugagandan keyin yuboradi.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: oxirgisi to'g'ridan-to'g'ri hovuzdan `ManagedBuf` qaytaradi, boshqa baytlar sonini qaytarmaydi.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: zero-copy mavjud bo'lmaganda oddiy yuborishga qaytadi, yadroga topshirilgan baytlar sonini qaytaradi, nusxa olinmaganiga kafolat bermaydi.
- `tcp_shutdown`: `Shutdown` bo'yicha yarim yoki to'liq yopadi.

`AsDriverSock<D>` socket o'ramasidan drayver va tutqichni ochib beradi: `driver` `&Rc<D>` qaytaradi, `driver_sock` `&D::Sock` qaytaradi.

`KtlsKey` yadro TLS offloadingining kalit materialini saqlaydi: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` va `seq`; `key_slice` / `iv_slice` faqat haqiqiy baytlarni qaytaradi; `Debug` kalitni yashiradi; destruktor volatile yozuv bilan nolga tenglashtiradi. `KtlsVersion` `Tls12` / `Tls13`, `KtlsCipher` `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` ixtiyoriy offloadingni taqdim etadi: standart bo'yicha `ktls_raw_fduhan`?

`UdpDriver` ham asinxron, ham bloklamaydigan ikkita yo'lni taqdim etadi.

- `udp_bind` / `udp_connect` / `udp_local_addr`; ulangandan keyin arzonroq bo'lgan ulangan datagramma chaqiruvlaridan foydalanish mumkin.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend qabul qilgandan keyin e'tiborsiz qoldirishi mumkin; `gso_max_seg` har bir segment yukining baytlar soni, 1 mavjud emasligini bildiradi.
- `udp_recv_from` / `udp_send_to`: bitta datagramma.
- `udp_recv_batch` / `udp_send_batch`: datagrammalar sonini qaytaradi, baytlar sonini emas.
- `udp_send_gso`: `seg_size` bo'yicha ketma-ket segmentlarga kesadi, umumiy yuk baytlar sonini qaytaradi, segmentlar sonini emas.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: faqat bir marta urinadi, faqat `WouldBlock` yoki `EAGAIN` da `None` qaytaradi.

`UdsDriver` mahalliy oqimlarni yo'l orqali birlashtiradi.

- `uds_bind`: tinglash tutqichini yaratadi va bog'laydi, bevosita drayver tomonidan egallanadi.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Xabarlar bilan birga nativ qoʻllovlar roʻyxatini atomar yuborish va qabul qilish.

`WatchDriver` va `MountWatchDriver` tizim kuzatuvi hamda hajm montaj oʻzgarishlarini bitta hodisa sikliga birlashtiradi.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` va `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` va `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` va `TtyDriver` platformalararo jararon boshlashi va terminal rejimi shartnomasini taqdim etadi, shu yerda `ProcSignal` `Interrupt`, `Terminate`, `Kill`, `Suspend` va `Resume` ni oʻz ichiga oladi.

`FsDriver` `IoDriver` dan yuqorida fayl va katalog amallarini taqdim etadi.

- `direct_supported`: standart bo'yicha `false`; rost bo'lganda chaqiruvchi tomon `OpenOpt::direct` ni sinab ko'radi.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: tutqichni iste'mol qiladi, yopilgandan keyin qayta ishlatish kompilyatsiya xatosi.
- `file_drop`: sinxron destruksiya shartnomasi, standart holatda taniqlikni to'g'ridan-to'g'ri tashlab yuboradi. `File` destruksiyasi uni chaqiruvchi threadda nol taqsimot bilan chiqarish orqali amalga oshiradi, `file_close` bilan ikki yo'nalishli tuzilmani hosil qiladi; backend deskriptor va qulf holatini sinxron ravishda qaytarish uchun yozib chiqishi mumkin.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` ochish variantlarini tavsiflaydi: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` va `mode`, standart bo'yicha hech qanday ruxsat so'ralmaydi, `mode` standart bo'yicha `0o666`. Backend `direct` ni ta'minlay olmasa, ochish muvaffaqiyatsiz tugaydi, jimgina buferlamaydi; `no_cache` e'tiborsiz qoldirilishi mumkin.

`SyncMode` `Data`, `Barrier` va `Full`, oxirgisi eng kuchli, qurilma kuchsizroq bo'lsa mavjud eng kuchli flushni bajaradi va muvaffaqiyat haqida xabar beradi. `Advise` `DontNeed`, `Sequential` va `Random`.

`FileStat` da `size`, `is_file`, `is_dir` va `mtime_ns` bor, o'zgartirish vaqti ishorali nanosekundlarda, epozdan oldin bo'lishi mumkin. `DirEntry` da `name`, `is_file` va `is_dir` bor, `name_str` nom UTF-8 bo'lmagan holda `None` qaytaradi.

`AsDriverFile<D>` `driver` va `driver_file` ni ochib beradi. `SendFileDriver` bir vaqtda `TcpDriver` va `FsDriver` ni talab qiladi, `send_file_raw` fayl oraliqini oqim tutqichiga yuboradi, uzatilgan baytlar sonini qaytaradi.

### Oqim traitlari va rejalashtirish hooki

Oqim traitlari faqat egalikni qarzga beradi, qaytarilgan future'lar `Send` cheklovini olib yurmaydi, `use<..>` qarz olishni aniq tutib oladi, shu sababli o'ram turlari `.await` bo'ylab `&mut` ni egalab turishi mumkin.

`AsyncReadRent` o'z buferiga tartib bo'yicha o'qiydi.

- `read`: muvaffaqiyatda `Ok(n)` `0..=buf_cap()` oralig'ida bo'ladi, bufer uchun bu `n` bayt initsializatsiya qilingan prefiks sifatida belgilanadi; `Ok(0)` kirish tugaganini yoki sig'im berilmaganini bildiradi.
- `read_vec`: elementlar bo'ylab tartib bo'yicha yozadi, birlashtirilgan buferga bir marta `read` bajarish bilan teng.
- `&mut T` avtomatik uzatiladi.

`AsyncWriteRent` o'z buferidan tartib bo'yicha yozadi.

- `write`: bir chaqiruvda ko'pi bilan bir marta topshiriladi, qisqa hisob normal holat; `Ok(0)` bufer bo'shligini yoki qabul qiluvchi tomon endi qabul qilmasligini bildiradi.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` avtomatik uzatiladi.

`AsyncReadAtRent` `&self` bilan ofsetda o'qiydi, fayl kursori o'lini surmaydi; `&T` va `&mut T` ikkalasi ham uzatiladi.

`AsyncWriteAtRent` `&mut self` bilan ofsetda yozadi, aralashib ketishning oldini olish uchun eksklyuziv; `&mut T` uzatiladi.

`AsyncReadManaged` faqat o'qish oynasini qarzga beradi, baytma-bayt nusxalashdan qochadi.

- `fill_buf`: darhol o'qiladigan oynani qaytaradi, bo'sh oyna kirish tugaganini bildiradi, qarz olish davrida oqimni boshqa o'zgartirib bo'lmaydi.
- `consume`: oldingi oynaning boshidan `amt` baytni iste'foga chiqaradi; oyna uzunligidan oshmasligi kerak, implementatsiya qisqartirishi yoki panic qilishi mumkin.
- `&mut T` avtomatik uzatiladi.

`LocalSpawn` o'z yadrosida boxlangan vazifani navbatga qo'yadi, vazifa `Send`siz, `Rc` va `RefCell` kabi bir oqimli holatlarni qamrab olishi mumkin; `&T` va `Rc<T>` uzatiladi.

`Clock` o'z yadrosidan monoton nanosekundlarni o'qiydi, boshlanish nuqtasi ixtiyoriy, faqat bir xil soatning o'qishlari bilan taqqoslash mumkin; `&T` va `Rc<T>` uzatiladi.

`ReclaimHook` tsiklning past chastotali bo'sh vaqt qayta yig'ib olishiga obuna bo'ladi, `on_reclaim` `now_ns` ni qabul qiladi va hook qancha holatni bo'shatishni hal qiladi; metod `&self` oladi, to'g'ridan-to'g'ri `Rc<dyn ReclaimHook>` bilan ro'yxatdan o'tishi mumkin; `&T` va `Rc<T>` uzatiladi.

### Xatolar va natijalar

`BufResult<T, B>` `(io::Result<T>, B)` hisoblanadi, muvaffaqiyatsiz bo'lsa ham buferni birga qaytaradi, to'g'ridan-to'g'ri `let (res, buf)` bilan destruktsiyalash mumkin.

`TraitError` `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` va `InvalidArg` ni qamrab oladi, `io::Error` ga aylantiriladi: `Io` o'z holicha uzatiladi, qolgan variantlar mos ravishda `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` va `InvalidInput` ga moslanadi.

`assert_size!` kompilyatsiya vaqtida bayt hajmini qatiy belgilaydi: `assert_size!(T, 64)` aynan 64 ga teng, `assert_size!(T <= 24)` faqat 24 dan oshishni taqiqlaydi.

`assert_align!` kompilyatsiya vaqtida tekislanishni qatiy belgilaydi: `assert_align!(T, 64)` tekislanish aynan 64 bayt bo'lishini talab qiladi.
