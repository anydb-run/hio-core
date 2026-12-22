[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio رن ٹائم کی خالص کنٹریکٹ پرت، جو بفر ہینڈ اوور، اسکیٹر-گیڈر، ڈیٹاگرام بیچنگ، ہارڈویئر ٹوپولوجی، کراس کور ویک اپ، اور پلیٹ فارم، پروٹوکول اور فائل ڈرائیور انٹرفیس کو احاطہ کرتی ہے۔

completion-based system calls کے دوران بفر کو اب بھی رکھنا ضروری ہوتا ہے، اسی لیے `IoBuf` بفر کو owner token اور kernel کو درکار address اور length میں توڑتا ہے، اور call واپس آنے کے بعد token سے بفر بحال کرتا ہے۔

same-layout token اصل heap buffer کو براہ راست overwrite کرتا ہے، توڑنے اور بحال کرنے سے کوئی اضافی allocation نہیں ہوتی؛ token layout مختلف ہو تو علیحدہ token table استعمال ہوتی ہے، اور unwind کے دوران پہلے سے توڑے گئے عناصر بحال کیے جاتے ہیں۔

## بنیادی خصوصیات

- کوئی بیرونی انحصار نہیں: صرف standard library، errors اور diagnostics ہاتھ سے لکھے گئے، جو اوپری پرت کو شفاف طور پر forward کیے جاتے ہیں۔
- ایک بفر میں صفر اضافی allocation: `Vec<u8>`، `Box<[u8]>`، `Box<[u8; N]>`، `String` اور custom fixed-length frame کو توڑنا صرف ownership منتقل کرتا ہے۔
- container کو in place overwrite: `Vec<B>` اور `Box<[B]>` جب token اور elements کا layout ایک ہو تو اصل heap buffer کو براہ راست overwrite کرتے ہیں، مختلف layout ہو تو ہی علیحدہ token table allocate ہوتی ہے؛ توڑنے کے دوران panic unwind پہلے سے بنائے گئے tokens کو بحال کرتا ہے، عناصر leak نہیں ہوتے۔
- کوئی platform branch نہیں: کسی بھی platform کی conditional compilation نہیں آتی، probe، core pinning اور wakeup ہر system backend نافذ کرتا ہے۔
- واحد راستے سے export: تمام public types crate root سے براہ راست import ہوتے ہیں، مثلاً `hio_trait::UdpBatch`۔
- compile-time layout assertions: `assert_size!` اور `assert_align!` کلیدی ساختوں کے byte size اور alignment کو fix کرنے کے لیے استعمال ہوتے ہیں۔

## استعمال اور انٹرفیس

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

مکمل ڈیمو [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs) میں دیکھیں۔

## انٹرفیس

buffer، scatter-gather اور batching traits سب `unsafe` ہیں: implementer کو یقینی بنانا ہوتا ہے کہ addresses borrow کی مدت میں مستحکم رہیں، اور token allocation کی مکمل ownership رکھے۔

### بفر ہینڈ اوور

`IoBuf` صرف پڑھنے والا بفر ہے۔

- `as_init`: initialized prefix۔
- `buf_ptr` / `buf_len` / `is_empty`: prefix کا address، length اور emptiness check۔
- `into_raw`: owner token، address اور length میں توڑتا ہے۔
- `from_raw`: token سے buffer بحال کرتا ہے، اور پڑھنے اور لکھنے دونوں توڑنے والے راستوں سے پیدا ہونے والے tokens قبول کرتا ہے۔

`IoBufMut` قابلِ نوشت buffer ہے، جو `IoBuf` اور `SetLen` سے وراثت لیتا ہے۔

- `as_uninit`: پوری capacity کا uninitialized view۔
- `buf_mut_ptr` / `buf_cap`: قابلِ نوشت address اور کل capacity۔
- `into_raw_mut`: token، قابلِ نوشت address اور پوری capacity میں توڑتا ہے۔

`SetLen` نظر آنے والی initialized length کو ایڈجسٹ کرتا ہے۔

- `set_len`: نئی length capacity سے تجاوز نہ کرے، اس کے نیچے کے bytes لازماً initialized ہوں؛ جس buffer میں باقی capacity نہ ہو وہ پورا حصہ نظر آتا رہتا ہے۔

`IoBuf` `Vec<u8>`، `Box<[u8]>`، `Box<[u8; N]>`، `String`، `&'static [u8]` اور `&'static str` پر implement ہے؛ `IoBufMut` اور `SetLen` صرف پہلی تین پر implement ہیں۔

### اسکیٹر-گیڈر

`IoSliceRaw` اور `IoSliceMutRaw` `iovec` کے مطابق `#[repr(C)]` entries ہیں، ہر ایک خالی entry constant `EMPTY` فراہم کرتا ہے؛ `WSABUF` کا layout مختلف ہے، اسے فیلڈ بہ فیلڈ تبدیل کرنا ہوتا ہے۔

`IoVecBuf` صرف پڑھنے والا buffer vector ہے۔

- `vec_len` / `total_len`: عناصر کی تعداد اور initialized lengths کا مجموعہ۔
- `into_raw_vec`: `min(vec_len, dst_li.len())` entries لکھتا ہے اور لکھی گئی تعداد واپس کرتا ہے۔
- `from_raw`: token سے container بحال کرتا ہے۔

`IoVecBufMut` قابلِ نوشت buffer vector ہے۔

- `vec_len` / `total_cap`: عناصر کی تعداد اور capacities کا مجموعہ۔
- `into_raw_mut_vec`: `min(vec_len, dst_li.len())` قابلِ نوشت entries لکھتا ہے۔
- `from_raw`: token سے container بحال کرتا ہے۔
- `set_vec_len`: ترتیب سے کل length مختص کرتا ہے، بعد والے elements صفر کیے جاتے ہیں۔

`[B; N]` token کو stack پر رکھتا ہے؛ `Vec<B>` اور `Box<[B]>` جب token اور elements کا layout ایک ہو تو in place overwrite کرتے ہیں، مختلف layout پر ہی علیحدہ token table بنتی ہے۔

### ڈیٹاگرام بیچنگ

`UdpBatch` ایک call میں بھیجے جانے والے datagrams کا batch ہے۔

- `batch_len` / `batch_cap`: موجودہ datagrams کی تعداد اور زیادہ سے زیادہ slots کی تعداد۔
- `into_raw_batch`: payload entries اور destination addresses ایک ساتھ لکھتا ہے، لکھی گئی تعداد `batch_len`، payload table اور address table تینوں میں سے کم سے کم ہوتی ہے۔
- `from_raw_batch`: token سے batch بحال کرتا ہے۔

`UdpBatchMut` ایک call میں وصول ہونے والے datagrams کا batch ہے۔

- `batch_len` / `batch_cap`: slots کی تعداد اور زیادہ سے زیادہ slots۔
- `into_raw_mut_batch`: قابلِ نوشت payload entries لکھتا ہے۔
- `from_raw_mut_batch`: token سے batch بحال کرتا ہے۔
- `set_batch_len`: ترتیب سے metadata لاگو کرتا ہے، غیر رپورٹ شدہ آخری slots صفر کیے جاتے ہیں، `batch_len` تبدیل نہیں ہوتا۔

`UdpPktMeta` ایک datagram کے completion کا metadata ہے۔

- `addr`: وصول کے وقت source address یا ارسال کے وقت destination address۔
- `len`: payload length۔
- `gso_seg`: receive-side offload کی رپورٹ کردہ segment byte size، segments کی تعداد نہیں۔
- `ecn`: datagram کا explicit congestion notification bit۔

### ہارڈویئر ٹوپولوجی اور کور پننگ

`Topology` process کے دستیاب logical cores بیان کرتا ہے، اور placement policy کے مطابق pinning target منتخب کرتا ہے۔

- `probe`: مقامی topology probe کرتا ہے۔
- `allowed_cpu_li`: process کے چل سکنے والے cores کا subset، جو container `cpuset` اور `taskset` limits کو ظاہر کرتا ہے۔
- `select_core_li`: `Placement` کے مطابق زیادہ سے زیادہ `cnt` cores منتخب کرتا ہے؛ `cnt` 0 ہو یا available set خالی ہو تو خالی list واپس کرتا ہے۔
- `pin_current` / `pin_verify`: موجودہ thread کو مخصوص core پر pin کرتا ہے، اور واپس پڑھ کر verify کرتا ہے۔

`Placement` کا طے شدہ `PerfCoreFirst` ہے: پہلے تمام performance cores کے main threads لیے جاتے ہیں، پھر efficiency cores کے main threads، آخر میں دونوں قسم کے cores کے hyper-thread بھائیوں کو پورا کیا جاتا ہے؛ `Auto` پہلے physical cores بھرتا ہے پھر بھائی cores استعمال کرتا ہے، بڑے/چھوٹے cores میں فرق نہیں؛ `PinList` کال کرنے والے کی ترتیب برقرار رکھتا ہے، available set سے باہر نمبر چھوڑ دیتا ہے، دہرائے گئے نمبر میں صرف پہلی بار آیا ہوا رکھتا ہے۔

`CpuInfo` `id`، `kind` (`Perf` / `Eff`)، `numa` اور `smt_group` ریکارڈ کرتا ہے؛ ایک ہی physical core کے threads `smt_group` مشترکہ رکھتے ہیں۔ `CoreId` اور `NumaId` متعلقہ identifier types ہیں۔

### کراس کور ویک اپ اور ڈراپ ٹکٹس

ہر core اپنی `!Send` task state کا واحد مالک ہے، دوسرا core اور بیرونی thread اسے release نہیں کر سکتے۔ `DropTicket` صرف pointer اور اس کے release function کو تخلیق کرنے والے core کو واپس بھیجتا ہے، جہاں اس core کا thread اسے execute کرتا ہے۔

- `RemoteWake`: `wake` target core کے event loop میں interruption ڈالتا ہے؛ `wake_from_core` طے شدہ طور پر `wake` کو forward کرتا ہے، backend direct path کے لیے specialize کر سکتا ہے۔
- `DropReturn::send_ticket`: producer ticket کو target core میں واپس ڈالتا ہے؛ ناکامی پر ticket واپس لے لیا جاتا ہے، دوبارہ کوشش کی جا سکتی ہے یا owner core کے قابلِ رسائی ہونے تک بعد میں release کرنے کے لیے رکھا جا سکتا ہے۔
- `WakeSink`: target core کی طرف ticket queue، `drop_return` producer handle لیتا ہے، `drain_ticket_li` ایک ایک کر کے execute کرتا ہے اور تعداد واپس کرتا ہے، `has_pending` main loop کو فیصلہ کرنے دیتا ہے کہ drain درکار ہے یا نہیں؛ closure کو ticket لازماً execute کرنا یا hold کرنا ہوتا ہے، drop کرنا اس allocation کو leak کرنا ہے جس کی وہ حفاظت کرتا ہے۔
- `DropTicket`: unsafe `new` pointer اور release function کو wrap کرتا ہے، `exec_on_owner` owner core پر execute کرتا ہے؛ نہ `Copy` ہے نہ `Drop`، ایک ہی ticket دو بار execute نہیں ہو سکتا، drop کرنا واضح leak ہے، غلط thread پر خاموشی سے release کرنا نہیں۔

### پلیٹ فارم اور مشترکہ نیٹ ورکنگ

`Platform` ایک بار backend منتخب کرتا ہے، اور `Topo`، `Wake` اور `Driver` کو associate کرتا ہے۔

- `probe_topo`: hardware topology probe کرتا ہے۔
- `new_driver`: `DriverCfg` کے مطابق event loop driver اور wakeup handle بناتا ہے، driver `Rc` کے طور پر واپس آتا ہے اور اسی thread میں رہتا ہے جس نے اسے بنایا۔

`IoDriver` single-core thread سے چلایا جاتا ہے۔

- `flush_submit`: قطار میں لگے operations submit کرتا ہے اور kernel کو دیے گئے کی تعداد واپس کرتا ہے؛ ہر round میں کتنا submit ہوگا یہ `submit_all` طے کرتا ہے۔
- `submit_wait`: پہلے submit پھر completion کا انتظار؛ `None` completion، wakeup یا signal تک انتظار کرتا ہے، `Some` انتظار کی مدت محدود کرتا ہے۔
- `reclaim_idle`: idle reclaim hook، تقریباً ہر سیکنڈ ایک بار، طے شدہ طور پر خالی implementation۔
- `local_wake`: اس loop کا wakeup handle حاصل کرتا ہے۔

`DriverCfg` ring capacity بیان کرتا ہے، اور backends میں مشترک ہے۔

- طے شدہ `sq_cap` 256 ہے، `cq_mult` 2 ہے، `fixed_fd_cap` 0 ہے، اور `submit_all` `true` ہے۔
- `cq_mult` completion queue کا submission queue کے مقابلہ multiplier ہے، 1 سے بڑا ہو تو loop کے busy ہونے کے دوران آنے والے completions جذب کر سکتا ہے۔
- `fixed_fd_cap` کے 0 ہونے پر descriptor کی fixed registration بند ہو جاتی ہے، backend ہر operation کے ساتھ descriptor submit کرنے پر واپس آ جاتا ہے۔
- `submit_all` درست ہو تو ہر round میں تمام قطار میں لگے operations submit ہوتے ہیں، ورنہ بیچوں میں submit ہوتے ہیں۔

`NetDriver` `IoDriver` کے اوپر صرف handles اور buffer pool کا تعین کرتا ہے۔

- associated types: threads کے درمیان منتقل ہو سکنے والا `UnboundSock`، driver کے پاس موجود `Sock` اور `BufPool`، اور pool سے نکالا گیا `ManagedBuf`۔
- `sock_open` / `sock_adopt`: پہلا driver والے thread میں unregistered handle کھولتا اور configure کرتا ہے، واپس آنے والا `UnboundSock` threads کے درمیان منتقل ہو سکتا ہے؛ دوسرا target core کے thread میں اسے adopt کرتا ہے، ہر handle صرف ایک بار adopt ہوتا ہے۔
- `sock_from_std_tcp` / `sock_from_std_udp`: standard library کے پہلے سے connected یا bound handles کو adopt کرتے ہیں، descriptor دوبارہ نہیں کھولتے۔
- `buf_pool_new`: `buf_cap` تعداد میں `buf_len` bytes والے buffers کا pool بناتا ہے۔
- `sock_close`: handle بند کرتا ہے، اور kernel کے descriptor release کرنے کے بعد complete ہوتا ہے۔
- `sock_drop`：مہمور تباہی کنٹرکٹ، ڈیفالٹ طور پر ہینڈل کو براہِ راست چھوڑ دیا جاتا ہے۔ اوپری سطح کی تباہی اس کے ذریعے کالنگ تھریڈ میں صفر ایلوکیشن سے ریلیز کرتی ہے، کوئی ٹاسک قطار میں نہیں ڈالتی، نہ ایونٹ لوپ کے چلنے کا مطالبہ کرتی ہے؛ بیک اینڈ اوریٹرِیٹ کر سکتا ہے تاکہ رجسٹر یا ریڈی سلاٹ فوری واپس کروا سکے۔

`Domain` `V4` / `V6` ہے، `from_addr` address سے family لیتا ہے۔ `SockType` `Stream` / `Dgram` ہے۔ `SockCfg` کھولنے کے وقت کے options بیان کرتا ہے: `reuse_addr`، `reuse_port`، `nodelay`، `snd_buf`، `rcv_buf` اور `v6_only`، طے شدہ طور پر سب بند یا `None`، جو system طے کرتا ہے۔

### آرتھوگونل پروٹوکولز اور فائل ڈرائیور

`TcpDriver` `NetDriver` کے اوپر byte stream operations فراہم کرتا ہے۔

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`۔
- `tcp_accept_unbound`: unregistered handle اور peer address واپس کرتا ہے، handle کو بعد میں `sock_adopt` adopt کرتا ہے۔
- `tcp_connect` / `tcp_connect_with`: دوسرا handshake کے اندر پہلا payload لے جا سکتا ہے، جو backend یہ نہیں کر سکتا وہ connection مکمل ہونے کے بعد بھیجتا ہے۔
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: آخری pool سے براہ راست `ManagedBuf` لے آتا ہے، اب bytes کی تعداد واپس نہیں کرتا۔
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: zero-copy دستیاب نہ ہو تو عام send پر واپس آتا ہے، kernel کو دیے گئے bytes واپس کرتا ہے، اور copy نہ ہونے کی ضمانت نہیں دیتا۔
- `tcp_shutdown`: `Shutdown` کے مطابق half-close یا full close کرتا ہے۔

`AsDriverSock<D>` socket wrapper سے driver اور handle ظاہر کرتا ہے: `driver` `&Rc<D>` واپس کرتا ہے، `driver_sock` `&D::Sock` واپس کرتا ہے۔

`KtlsKey` kernel TLS offload کی key material رکھتا ہے: `version`، `cipher`، `key`، `key_len`، `iv`، `iv_len`، `salt` اور `seq`؛ `key_slice` / `iv_slice` صرف valid bytes واپس کرتے ہیں؛ `Debug` keys چھپاتا ہے؛ destructor volatile write سے zero کرتا ہے۔ `KtlsVersion` `Tls12` / `Tls13` ہے، `KtlsCipher` `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305` ہے۔

`AsKtlsFd` اختیاری offload فراہم کرتا ہے: طے شدہ طور پر `ktls_raw_fd` `None` واپس کرتا ہے، `install_ktls` unsupported واپس کرتا ہے، اور `&T` اور `&mut T` خودبخود forward ہوتے ہیں۔

`UdpDriver` بیک وقت async اور non-blocking دونوں راستے فراہم کرتا ہے۔

- `udp_bind` / `udp_connect` / `udp_local_addr`؛ connect کے بعد سستے connected-datagram calls استعمال کیے جا سکتے ہیں۔
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend قبول کر کے نظر انداز کر سکتا ہے؛ `gso_max_seg` فی segment payload bytes کی تعداد ہے، 1 کا مطلب دستیاب نہیں۔
- `udp_recv_from` / `udp_send_to`: ایک واحد datagram۔
- `udp_recv_batch` / `udp_send_batch`: datagrams کی تعداد واپس کرتے ہیں، bytes کی تعداد نہیں۔
- `udp_send_gso`: `seg_size` کے مطابق مسلسل segments میں کاٹتا ہے، payload کے کل bytes واپس کرتا ہے، segments کی تعداد نہیں۔
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: صرف ایک بار کوشش کرتے ہیں، صرف `WouldBlock` یا `EAGAIN` پر `None` واپس کرتے ہیں۔

`UdsDriver` path کے ذریعے local streams کو یکجا کرتا ہے۔

- `uds_bind`: listening handle بناتا اور bind کرتا ہے، جو براہ راست driver کے پاس ہوتا ہے۔
- `uds_listen` / `uds_accept_unbound` / `uds_connect`۔
- `uds_recv` / `uds_send` / `uds_shutdown`۔
- `UdsHandlePassDriver`：پیغام کے ہمراہ نیٹو ہینڈل کی فہرست کو ایٹومک طور پر بھیجتا اور وصول کرتا ہے۔

`WatchDriver` اور `MountWatchDriver` سسٹم مانیٹرنگ اور وول ماؤنٹ میں تبدیلیوں کو ایک ہی ایونٹ لوپ میں ضم کرتے ہیں۔

- `WatchDriver`：`dir_watch_open`/`dir_watch_next`/`dir_watch_close`، `proc_wait_exit` اور `raw_fd_wait`۔
- `MountWatchDriver`：`mount_watch_open`/`mount_watch_next`/`mount_watch_close` اور `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`)۔

`ProcSpawnDriver` اور `TtyDriver` کراس پلیٹ فارم پروسیس اسپاؤننگ اور ٹرمینل موڈ کے معاہدے فراہم کرتے ہیں، جن میں `ProcSignal` میں `Interrupt`، `Terminate`، `Kill`، `Suspend` اور `Resume` شامل ہیں۔

`FsDriver` `IoDriver` کے اوپر file اور directory operations فراہم کرتا ہے۔

- `direct_supported`: طے شدہ طور پر `false`؛ درست ہو تو caller ہی `OpenOpt::direct` کی کوشش کرتا ہے۔
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`۔
- `file_close`: handle consume کرتا ہے، بند کرنے کے بعد دوبارہ استعمال compile error ہے۔
- `file_drop`：مہمور تباہی کنٹرکٹ، ڈیفالٹ طور پر ہینڈل کو براہِ راست چھوڑ دیا جاتا ہے۔ `File` کی تباہی کے دوران اس کے ذریعے کالنگ تھریڈ میں صفر ایلوکیشن سے ریلیز ہوتی ہے، `file_close` کے ساتھ دوہری ریل بناتی ہے؛ بیک اینڈ اوریٹرِیٹ کر سکتا ہے تاکہ ڈیسکرپٹر اور لاک اسٹیٹس مہمور طور پر واپس کروا سکے۔
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`۔

`OpenOpt` open options بیان کرتا ہے: `read`، `write`، `create`، `create_new`، `truncate`، `append`، `direct`، `no_cache` اور `mode`، طے شدہ طور پر کوئی permission نہیں مانگی جاتی، `mode` کا طے شدہ `0o666` ہے۔ backend `direct` پورا نہ کر سکے تو open ناکام ہوتا ہے، خاموشی سے buffering نہیں کرتا؛ `no_cache` نظر انداز ہو سکتا ہے۔

`SyncMode` `Data`، `Barrier` اور `Full` ہے، آخری سب سے مضبوط ہے، device کمزور ہو تو دستیاب مضبوط ترین flush انجام دیتا ہے اور کامیابی report کرتا ہے۔ `Advise` `DontNeed`، `Sequential` اور `Random` ہے۔

`FileStat` میں `size`، `is_file`، `is_dir` اور `mtime_ns` شامل ہیں، modification time signed nanoseconds میں ہے، اور epoch سے پہلے بھی ہو سکتا ہے۔ `DirEntry` میں `name`، `is_file` اور `is_dir` شامل ہیں، `name_str` نام کے non-UTF-8 ہونے پر `None` واپس کرتا ہے۔

`AsDriverFile<D>` `driver` اور `driver_file` ظاہر کرتا ہے۔ `SendFileDriver` بیک وقت `TcpDriver` اور `FsDriver` کا تقاضا کرتا ہے، `send_file_raw` فائل کے range کو stream handle پر بھیجتا ہے اور منتقل شدہ bytes کی تعداد واپس کرتا ہے۔

### اسٹریم ٹریٹس اور شیڈولنگ ہکس

stream traits صرف ownership borrow کرتے ہیں، واپس آنے والے futures سب `Send` bound کے بغیر ہیں، `use<..>` borrow کو درست طریقے سے capture کرتا ہے، اسی لیے wrapper types `.await` کے پار `&mut` رکھ سکتی ہیں۔

`AsyncReadRent` اپنے buffer میں ترتیب سے پڑھتا ہے۔

- `read`: کامیابی پر `Ok(n)`، `0..=buf_cap()` میں، buffer کے لیے یہ `n` bytes initialized prefix ہیں؛ `Ok(0)` input کا اختتام یا capacity فراہم نہ ہونا ظاہر کرتا ہے۔
- `read_vec`: عناصر کے پار ترتیب سے لکھتا ہے، جو جوڑے گئے buffer پر ایک بار `read` کے برابر ہے۔
- `&mut T` خودبخود forward ہوتا ہے۔

`AsyncWriteRent` اپنے buffer سے ترتیب سے لکھتا ہے۔

- `write`: ایک call میں زیادہ سے زیادہ ایک submit، short count معمول ہے؛ `Ok(0)` buffer خالی ہونا یا receiver کے مزید قبول نہ کرنے کو ظاہر کرتا ہے۔
- `write_vec`، `flush`، `shutdown`۔
- `&mut T` خودبخود forward ہوتا ہے۔

`AsyncReadAtRent` `&self` کے ساتھ آفسیٹ پر پڑھتا ہے، file cursor آگے نہیں بڑھاتا؛ `&T` اور `&mut T` دونوں forward ہوتے ہیں۔

`AsyncWriteAtRent` `&mut self` کے ساتھ آفسیٹ پر لکھتا ہے، interleaving سے بچنے کے لیے exclusive ہے؛ `&mut T` forward ہوتا ہے۔

`AsyncReadManaged` صرف پڑھنے والی window borrow دیتا ہے، byte بہ byte copy سے بچاتا ہے۔

- `fill_buf`: فوری پڑھنے کے قابل window واپس کرتا ہے، خالی window input کا اختتام ظاہر کرتی ہے، borrow کے دوران stream کو مزید حرکت نہیں دی جا سکتی۔
- `consume`: پچھلی window کے سرے سے `amt` bytes retire کرتا ہے؛ وہ window کی لمبائی سے تجاوز نہ کرے، implementation کاٹ سکتی ہے یا panic کر سکتی ہے۔
- `&mut T` خودبخود forward ہوتا ہے۔

`LocalSpawn` اس کے اپنے core پر ایک boxed task قطار میں لگاتا ہے، task `Send` نہیں ہوتا، اور `Rc` اور `RefCell` جیسی single-threaded state capture کر سکتا ہے؛ `&T` اور `Rc<T>` forward ہوتے ہیں۔

`Clock` اپنے core سے monotonic nanoseconds پڑھتا ہے، origin کوئی بھی، صرف اسی clock کے readings سے موازنہ ہو سکتا ہے؛ `&T` اور `Rc<T>` forward ہوتے ہیں۔

`ReclaimHook` loop کی کم تعدد idle reclaim کو subscribe کرتا ہے، `on_reclaim` `now_ns` وصول کرتا ہے اور hook فیصلہ کرتا ہے کہ کتنی state release کرنی ہے؛ method `&self` لیتی ہے، اس لیے براہ راست `Rc<dyn ReclaimHook>` کے طور پر register کیا جا سکتا ہے؛ `&T` اور `Rc<T>` forward ہوتے ہیں۔

### خرابیاں اور نتائج

`BufResult<T, B>` دراصل `(io::Result<T>, B)` ہے، ناکامی پر بھی buffer ساتھ واپس کرتا ہے، اسے براہ راست `let (res, buf)` سے destruct کر سکتے ہیں۔

`TraitError` میں `Io`، `Unsupported`، `Canceled`، `Closed`، `InvalidLen { len, cap }` اور `InvalidArg` شامل ہیں، اور اسے `io::Error` میں تبدیل کیا جا سکتا ہے: `Io` بغیر تبدیلی کے گزر جاتا ہے، باقی variants بالترتیب `Unsupported`، `Interrupted`، `BrokenPipe`، `InvalidData` اور `InvalidInput` پر map ہوتے ہیں۔

`assert_size!` compile time پر byte size مقرر کرتا ہے: `assert_size!(T, 64)` بالکل 64 کے برابر، `assert_size!(T <= 24)` صرف 24 سے تجاوز کو ممنوع کرتا ہے۔

`assert_align!` compile time پر alignment مقرر کرتا ہے: `assert_align!(T, 64)` تقاضا کرتا ہے کہ alignment بالکل 64 bytes ہو۔
