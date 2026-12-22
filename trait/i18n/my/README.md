[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio runtime ၏ contract layer သာလေး ဖြစ်ပြီး buffer handoff, scatter-gather, data batch processing, hardware topology, cross-core wake, နှင့် platform, protocol, file driver interfaces တို့ကို အကျယ်အဝန်း ကြာသည်။

completion-type system call များသည် in-flight အချိန်တွင် buffer ကို ဆက်ထိန်းထားရသဖြင့် `IoBuf` သည် buffer ကို owner token နှင့် kernel က အသုံးပြုလိုသော address, length အဖြစ် ချေကွဲစေပြီး call ပြန်ရောက်မှ token ဖြင့် ပြန်အစစ်အမှန် ပြန်ထောက်လှမ်းသည်။

layout အတူတူ token များသည် မူရင်း heap buffer ကို တိုက်ရိုက် ပြန်ရေးသည်; ချေကွဲခြင်း နှင့် ပြန်ထောက်လှမ်းခြင်း တို့သည် additional allocation မရှိစေသည်; token layout မတူလျှင် independent token table သို့ ပြောင်းသွားပြီး expand လုပ်ချိန်တွင် နောက်ဆုံး ချေကွဲထားသော element များကို ပြန်ထော့လှမ်းသည်။

## အဓိက အင်အား

- external dependency သုည: standard library သာ သုံးသည်; error နှင့် diagnostic များကို လက်ဖြင့် ရေးသားထားပြီး upper layer တို့အတွက် တစ်သွားလျှင် ဖြည့်စွက် forwarding လုပ်ပေးသည်။
- single buffer တစ်ခုအတွက် additional allocation သုည: `Vec<u8>`၊ `Box<[u8]>`၊ `Box<[u8; N]>`၊ `String` နှင့် custom fixed-length frame များ၏ ချေကွဲခြင်းသည် ownership တိုက်ရိုက် handoff သာ ဖြစ်သည်။
- container များ in-place rewrite: `Vec<B>` နှင့် `Box<[B]>` သည် token နှင့် element layout တူလျှင် မူရင်း heap buffer ကို တိုက်ရိုက် ပြန်ရေးသည်; layout မတူလျှင် အသီးသီး token table allocation လုပ်သည်; ချေကွဲလုပ်နေစဉ် panic expand ဖြစ်လျှင် နောက်ဆုံး ထွက်ပေါ်သော token များကို ပြန်ထော့လှမ်းပြီး element များ မ leak လှမ်းမည်။
- platform branch သုည: platform-conditional compilation မည်သည့်ဟုန်မှ မပေါ်လေ; probe, core-pinning, wake တို့ကို system backend အလိုက် သီးသန့် implement လုပ်ထားသည်။
- single-path export: ပေါ်ခွန် public type များအားလုံးကို crate root မှ တိုက်ရိုက် import လုပ်သည်၊ ဥပမာ `hio_trait::UdpBatch`။
- compile-time layout assertion: `assert_size!` နှင့် `assert_align!` များသည် သာဓက structure များ၏ byte size နှင့် alignment ကို ချိတ်တွဲရန် အသုံးပြုသည်။

## အသုံးပြုပုံနှင့် interfaces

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

တစ်လျှစ်လုံး demo သည် [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs) တွင် ပါဝင်သည်။

## Interfaces

buffer, scatter-gather, batch traits များအားလုံးသည် `unsafe` ဖြစ်သည်: implementor များသည် borrow period အတွင်း address တည်ငြိမ်ကြောင်း နှင့် token သည် allocation ownership ကို တစ်သမတ်စုံ တာဝန်ယူကြောင်း ကျေခံရမည်။

### Buffer handoff

`IoBuf` - read-only buffer။

- `as_init` - initialized prefix။
- `buf_ptr` / `buf_len` / `is_empty` - prefix ၏ address, length နှင့် empty check။
- `into_raw` - owner token, address, length အဖြစ် ချေကွဲသည်။
- `from_raw` - token များဖြင့် buffer ကို ပြန်ထော့လှမ်းသည်; read/write နှစ်လမ်းလုံးမှ ချေကွဲထွက်သော token များကို တကွ လက်ခံသည်။

`IoBufMut` - mutable buffer, `IoBuf` နှင့် `SetLen` မှ inherit လုပ်သည်။

- `as_uninit` - full capacity ၏ uninitialized view။
- `buf_mut_ptr` / `buf_cap` - writable address နှင့် total capacity။
- `into_raw_mut` - token, writable address, full capacity အဖြစ် ချေကွဲသည်။

`SetLen` - visible initialized length ကို adjust လုပ်သည်။

- `set_len` - စတင် length သည် capacity မှ မကျော်လွန်ရ; ၎င်းအောက် bytes များ initialized ဖြစ်ရမည်; remaining capacity မရှိသော buffer သည် တစ်လျှစ်လုံး visible ဖြစ်နေမည်။

`IoBuf` သည် `Vec<u8>`၊ `Box<[u8]>`၊ `Box<[u8; N]>`၊ `String`၊ `&'static [u8]`၊ `&'static str` တွင် implement လုပ်ထားသည်; `IoBufMut` နှင့် `SetLen` များသည် ပထမ သုံးမျိုးသာ implement လုပ်ထားသည်။

### Scatter-gather

`IoSliceRaw` နှင့် `IoSliceMutRaw` သည် `iovec` ကို ကိုယ်စားလှုပ်သော `#[repr(C)]` entries ဖြစ်ပြီး ၏ empty entry constant `EMPTY` ကို အသီးသီး ပေးသည်; `WSABUF` သည် layout မတူသဖြင့် field-by-field conversion လိုသည်။

`IoVecBuf` - read-only buffer vector။

- `vec_len` / `total_len` - element count နှင့် initialized lengths ၏ စုလွန်။
- `into_raw_vec` - `min(vec_len, dst_li.len())` entries ကို ရေးသားပြီး ပြန်ရေးသားသော count ကို return လုပ်သည်။
- `from_raw` - token များဖြင့် container ကို ပြန်ထော့လှမ်းသည်။

`IoVecBufMut` - mutable buffer vector။

- `vec_len` / `total_cap` - element count နှင့် capacities ၏ စုလွန်။
- `into_raw_mut_vec` - `min(vec_len, dst_li.len())` mutable entries ကို ရေးသားသည်။
- `from_raw` - token များဖြင့် container ကို ပြန်ထော့လှမ်းသည်။
- `set_vec_len` - total length ကို စဉ်တစ်ပြေးအတိုင်း assign လုပ်ပြီး နောက်လျှပ် elements များကို zero ထားသည်။

`[B; N]` သည် token များကို stack ပေါ်ထားသည်; `Vec<B>` နှင့် `Box<[B]>` သည် token နှင့် element layout တူလျှင် in-place rewrite လုပ်ပြီး layout မတူလျှင် token table ခုသစ် တည်ဆောက်သည်။

### Data batch processing

`UdpBatch` - single call တစ်ကြိမ်အတွက် send လုပ်မည့် datagram batch။

- `batch_len` / `batch_cap` - ယခု datagram count နှင့် max slot count။
- `into_raw_batch` - payload entries နှင့် destination addresses များကို တစ်ချိန်တည်း ရေးသားသည်; write count သည် `batch_len`၊ payload table, address table တို့အနက် အနိမ့်ဆုံးကို ယူသည်။
- `from_raw_batch` - token များဖြင့် batch ကို ပြန်ထော့လှမ်းသည်။

`UdpBatchMut` - single call တစ်ကြိမ်အတွက် receive လုပ်မည့် datagram batch။

- `batch_len` / `batch_cap` - slot count နှင့် max slot count။
- `into_raw_mut_batch` - mutable payload entries များကို ရေးသားသည်။
- `from_raw_mut_batch` - token များဖြင့် batch ကို ပြန်ထော့လှမ်းသည်။
- `set_batch_len` - metadata များကို စဉ်တစ်ပြေးအတိုင်း apply လုပ်ပြီး မပြသေးသော trailing slots များကို zero ထားသည်; `batch_len` ကို မပြောင်းလဲ။

`UdpPktMeta` - datagram တစ်ခု၏ completion metadata။

- `addr` - receive လုပ်သောအခါ source address, send လုပ်သောအခါ destination address။
- `len` - payload length။
- `gso_seg` - receive-side offload မှ report လုပ်သော segment byte size ဖြစ်ပြီး segment count မဟုတ်။
- `ecn` - datagram ၏ explicit congestion notification bit။

### Hardware topology နှင့် core pinning

`Topology` သည် process ၏ ရနိုင်သော logical cores များကို ဖော်ပြပြီး placement strategy အရ pinning target များကို ချ택သည်။

- `probe` - local topology ကို probe လုပ်သည်။
- `allowed_cpu_li` - process ၏ အလုပ်လုပ်နိုင်သော core subset, container `cpuset` နှင့် `taskset` restrictions များကို ပါဝင်ပြထားသည်။
- `select_core_li` - `Placement` အရ `cnt` ခန့် core များကို ချ택သည်; `cnt` သည် 0 သို့မဟုတ် available set သည် empty ဖြစ်လျှင် empty list ပြန်သည်။
- `pin_current` / `pin_verify` - ယခင် thread ကို သတ်မှတ်ထားသော core ပေါ်တွင် pin လုပ်ပြီး read-back verify လုပ်သည်။

`Placement` ၏ default သည် `PerfCoreFirst` - ပထမ performance core များ၏ primary threads များကို ယူပြီး efficiency core များ၏ primary threads များကို ယူကာနောက်မှ နှစ်မျိုးလုံး၏ SMT siblings များဖြင့် ဖြည့်သည်; `Auto` သည် physical cores များကို ပထမ ဖြည့်ပြီး sibling cores များကို သုံးသည်, large/small core မခွဲသည်; `PinList` သည် caller order ကို ထိန်းပြီး available set မှ မရှိသော number များကို ဖယ်ရှားသည်, duplicate number များတွင် ပထမဖြစ်ပွားမှုသာ ထားသည်။

`CpuInfo` သည် `id`၊ `kind` (`Perf` / `Eff`)၊ `numa`၊ `smt_group` များကို မှတ်တမ်းတင်သည်; physical core တစ်ခုတည်းပေါ်ရှိ thread များသည် `smt_group` ကို share လုပ်သည်။ `CoreId` နှင့် `NumaId` များသည် သက်ဆိုင်ရာ identifier type များဖြစ်သည်။

### Cross-core wake နှင့် drop tickets

core တစ်ခုချင်းစီသည် ကိုယ့် `!Send` task state ကို သီးသန့် မြတ်တတ်ထားပြီး အခြား core များနှင့် external thread များသည် ၎င်းကို မ release လှမ်းမည်။ `DropTicket` သည် pointer နှင့် ၎င်း၏ release function ကို creating core သို့သာ ပြန်ပို့ပြီး ထို core ၏ thread မှ ဖြတ်သန်းသည်။

- `RemoteWake` - `wake` သည် target core ၏ event loop ကို interrupt လုပ်သည်; `wake_from_core` သည် default တွင် `wake` သို့ forward လုပ်ပြီး backend များသည် direct-send path ကို specialize လုပ်နိုင်သည်။
- `DropReturn::send_ticket` - producer သည် ticket ကို target core သို့ ပြန်ပို့သည်; fail ဖြစ်လျှင် ticket ကို ပြန်ယူပြီး retry သို့မဟုတ် owner core ပျော်ပြီမှ release လုပ်ရန် နောက်သွင်းနိုင်သည်။
- `WakeSink` - target core side ၏ ticket queue; `drop_return` သည် producer handle ကို ယူသည်, `drain_ticket_li` သည် ticket တစ်ချင်းစီကို ဖြတ်သန်းပြီး count ကို ပြန်သည်, `has_pending` သည် main loop အတွက် မျှတရမည့်အမည်ကို ကြည့်ရန် ပေးသည်; closure များသည် ticket များကို ဖြတ်သန်း သို့မဟုတ် ထိန်းထားရမည်, ဖယ်ရှားလျှင် ၎င်းတို့၏ allocation များ leak ဖြစ်မည်။
- `DropTicket` - unsafe `new` သည် pointer နှင့် release function ကို wrap လုပ်သည်, `exec_on_owner` သည် owner core ပေါ်တွင် ဖြတ်သန်းသည်; `Copy` မဟုတ်, `Drop` မဟုတ်; ticket တစ်ခုတည်းကို နှစ်ကြိမ် မဖြတ်သန်းနိုင်, ဖယ်ရှားခြင်းသည် explicit leak ဖြစ်ပြီး wrong thread တွင် silently release မဟုတ်။

### Platform နှင့် shared networking

`Platform` သည် backend တစ်ခုကို သတ်မှတ်ပြီး `Topo`၊ `Wake`၊ `Driver` များကို associate လုပ်သည်။

- `probe_topo` - hardware topology ကို probe လုပ်သည်။
- `new_driver` - `DriverCfg` အရ event-loop driver နှင့် wake handle ကို ဖန်တီးသည်; driver သည် `Rc` အနေဖြင့် ပြန်ပြီး ၎င်းကို ဖန်တီးသော thread တွင် ထားရှိသည်။

`IoDriver` သည် single-core thread ဖြင့် လည်ပတ်သည်။

- `flush_submit` - queued operations များကို submit လုပ်ပြီး kernel သို့ ပေးအပ်သော count ကို ပြန်သည်; round တစ်ခုလျှင် ဘယ်လောက် submit လှမည်ကို `submit_all` သို့မဟုတ်မည်။
- `submit_wait` - ပထမ submit လုပ်ပြီး completion တွင် expect လုပ်သည်; `None` ဖြစ်လျှင် completion, wake, signal တွင် expect, `Some` ဖြစ်လျှင် wait duration ကို အကန့်အသတ် ပေးသည်။
- `reclaim_idle` - idle reclamation hook, roughly once per second, default no-op။
- `local_wake` - loop ဤ၏ wake handle ကို ယူသည်။

`DriverCfg` သည် ring capacity များကို ဖော်ပြပြီး backend များအားလုံးတွင် generic ဖြစ်သည်။

- Defaults: `sq_cap` = 256, `cq_mult` = 2, `fixed_fd_cap` = 0, `submit_all` = `true`။
- `cq_mult` သည် completion queue အတွက် submission queue ၏ ratio ဖြစ်ပြီး 1 ထက်ကြီးလျှင် loop ခိုင်လုံချိန်တွင် ပြန်လာသော completions များကို ဖြည့်စွက်နိုင်သည်။
- `fixed_fd_cap` သည် 0 ဖြစ်လျှင် descriptor fixed registration ကို ပိတ်ပြီး backend သည် operation တစ်ခုစီအတွက် descriptor များ submit လုပ်သောနည်းသို့ ပြန်သွားမည်။
- `submit_all` သည် true ဖြစ်လျှင် round တစ်ခုလျှင် queued operations များအားလုံးကို submit လုပ်ပြီး အခြားအရာများတွင် batch ပုံစံဖြင့် submit လုပ်မည်။

`NetDriver` သည် `IoDriver` ပေါ်တွင် handle နှင့် buffer pool conventions များသာ ပါဝင်သည်။

- Associated types: thread များအကြား move လှမ်းသော `UnboundSock`, driver ကို မြတ်တတ်သော `Sock` နှင့် `BufPool`, pool မှ ယူသော `ManagedBuf`။
- `sock_open` / `sock_adopt` - ပထမသည် driver ၏ thread တွင် unregistered handle ကို ဖွင့်ပြီး configure လုပ်သည်, ပြန်လာသော `UnboundSock` သည် thread များအကြား move လှမ်းနိုင်သည်; နောက်သည် target core thread တွင် adopt လုပ်ပြီး handle တစ်ခုချင်းစီကို တစ်ကြိမ်သာ adopt လုပ်သည်။
- `sock_from_std_tcp` / `sock_from_std_udp` - already connected သို့မဟုတ် already bound standard library handle များကို adopt လုပ်ပြီး descriptor များကို ဖြစ်စဉ်မပြန် ဖွင့်မည်။
- `buf_pool_new` - `buf_cap` ခန့် `buf_len` bytes buffer pool ကို ဖန်တီးသည်။
- `sock_close` - handle ကို ပိတ်ပြီး kernel မှ descriptor များ release ပြီးမှ complete လုပ်သည်။
- `sock_drop` : တိုက်ရိုက်ဖျက်ဆီးစာသဘောတူညီချက်၊ မူလအခြေခံအားဖြင့် handle ကို တိုက်ရိုက်လွှတ်ချေသည်။ အထက်တစ်ဆင့်ဖျက်ဆီးမှုသည် call ချိတ်ဆက် thread တွင် သာမကုန်ကျစရိတ်မရှိ (zero-allocation) ဖြင့် release လုပ်ပြီး၊ task မဟိုပြုခြင်းမရှိ၊ event loop ပိုင်ရှင်မလိုအပ်ပါ။ backend များသည် registration table သို့မဟုတ် ready slot များကို မတော့ရင်တက်ခံစီးစေရန် override လုပ်နိုင်သည်။

`Domain` သည် `V4` / `V6`, `from_addr` သည် address မှ family ကို ယူသည်။ `SockType` သည် `Stream` / `Dgram`။ `SockCfg` သည် open time options များကို ဖော်ပြသည်: `reuse_addr`၊ `reuse_port`၊ `nodelay`၊ `snd_buf`၊ `rcv_buf`၊ `v6_only` - defaults အားလုံး off သို့မဟုတ် `None`, system တွင် ဆုံးဖြတ်သည်။

### Orthogonal protocol နှင့် file drivers

`TcpDriver` သည် `NetDriver` ပေါ်တွင် byte-stream operations များကို ပေးသည်။

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`။
- `tcp_accept_unbound` - unregistered handle နှင့် peer address ကို ပြန်ပြီး handle ကို နောက်မှ `sock_adopt` ဖြင့် adopt လုပ်မည်။
- `tcp_connect` / `tcp_connect_with` - နောက်သည် handshake အတွင်း ပထမ payload segment ကို ပါဝင်စေနိုင်ပြီး မနိုင်သော backend များသည် connection ပြီးမှ send လုပ်မည်။
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed` - နောက်ဆုံးသည် pool မှ တိုက်ရိုက် `ManagedBuf` ကို ပြန်ယူပြီး byte count မပြန်တော့ပါ။
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc` - zero-copy မရရှိလျှင် regular send သို့ ပြန်သွားပြီး kernel သို့ ပေးအပ်သော byte count ကို ပြန်သည်, copy မရှိဟု မရေသား။
- `tcp_shutdown` - `Shutdown` အရ half-close သို့မဟုတ် full close။

`AsDriverSock<D>` သည် socket wrapper မှ driver နှင့် handle ကို expose လုပ်သည်: `driver` သည် `&Rc<D>` ပြန်ပြီး `driver_sock` သည် `&D::Sock` ပြန်သည်။

`KtlsKey` သည် kernel TLS offload key material များကို မှတ်တမ်းတင်သည်: `version`၊ `cipher`၊ `key`၊ `key_len`၊ `iv`၊ `iv_len`၊ `salt`၊ `seq`؛ `key_slice` / `iv_slice` များသည် valid bytes များသာ ပြန်သည်; `Debug` သည် key ကို ချေဖျက်သည်; drop တွင် volatile writes ဖြင့် zero လုပ်သည်။ `KtlsVersion` သည် `Tls12` / `Tls13`, `KtlsCipher` သည် `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`။

`AsKtlsFd` သည် optional offload ကို ပေးသည်: default တွင် `ktls_raw_fd` သည် `None` ပြန်ပြီး `install_ktls` သည် not-supported ပြန်သည်; `&T` နှင့် `&mut T` များသည် auto-forward လုပ်သည်။

`UdpDriver` သည် async နှင့် non-blocking paths များလုံးကို ပေးသည်။

- `udp_bind` / `udp_connect` / `udp_local_addr`؛ connect ပြီးမှ connected datagram calls များကို ဈေးသက်သောနည်းဖြင့် သုံးနိုင်သည်။
- `set_gro` / `gso_max_seg` / `set_tos_ecn`：backend များသည် accept လုပ်ပြီး ignore လုပ်နိုင်သည်; `gso_max_seg` သည် segment တစ်ခုလျှင် payload byte count, 1 သည် unavailable ဖြစ်သည်။
- `udp_recv_from` / `udp_send_to` - datagram တစ်ခု။
- `udp_recv_batch` / `udp_send_batch` - datagram count ကို ပြန်ပြီး byte count မဟုတ်။
- `udp_send_gso` - `seg_size` အရ consecutive segments အဖြစ် ချေကွဲပြီး total payload bytes ကို ပြန်သည်, segment count မဟုတ်။
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso` - တစ်ကြိမ်သာ attempt လုပ်ပြီး `WouldBlock` သို့မဟုတ် `EAGAIN` တွင်သာ `None` ပြန်သည်။

`UdsDriver` သည် path ဖြင့် local streams များကို ပေါင်းစည်းသည်။

- `uds_bind` - listening handle ကို ဖန်တီးပြီး bind လုပ်သည်, driver မှ တိုက်ရိုက် မြတ်တတ်ထားသည်။
- `uds_listen` / `uds_accept_unbound` / `uds_connect`။
- `uds_recv` / `uds_send` / `uds_shutdown`။
- `UdsHandlePassDriver`：မက်ဆေ့အလိုက် native handle စာရင်းကို အက်တမ်လိုအင်္ဂါဖြင့် ပို့လွှတ်ပြီး လက်ခံရယူသည်။

`WatchDriver` နှင့် `MountWatchDriver` တို့က စနစ်လက်မှတ်ပြနှင့် volume မှတ်တိုက်ပြောင်းလဲမှုများကို တစ်ခုတည်းသော event loop ထဲသို့ ပေါင်းစပ်လိုက်သည်။

- `WatchDriver`：`dir_watch_open`/`dir_watch_next`/`dir_watch_close`၊ `proc_wait_exit` နှင့် `raw_fd_wait`။
- `MountWatchDriver`：`mount_watch_open`/`mount_watch_next`/`mount_watch_close` နှင့် `mount_list`（`Mounted`/`Unmounted`/`Remounted`/`Overflow`）။

`ProcSpawnDriver` နှင့် `TtyDriver` တို့က platform များဖြင့် process spawn နှင့် terminal mode စည်းကမ်းချက်ကို ဖွင့်လှပ်ပေးပြီး၊ `ProcSignal` သည် `Interrupt`၊ `Terminate`၊ `Kill`၊ `Suspend` နှင့် `Resume` တို့ကို လွှမ်းခြုံပါသည်။

`FsDriver` သည် `IoDriver` ပေါ်တွင် file နှင့် directory operations များကို ပေးသည်။

- `direct_supported` - default သည် `false`; true ဖြစ်လျှင် caller များမှ `OpenOpt::direct` ကို attempt လုပ်မည်။
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`။
- `file_close` - handle ကို consume လုပ်ပြီး close ပြီးမှ သုံးလျှင် compile error ဖြစ်မည်။
- `file_drop` : တိုက်ရိုက်ဖျက်ဆီးစာသဘောတူညီချက်၊ မူလအခြေခံအားဖြင့် handle ကို တိုက်ရိုက်လွှတ်ချေသည်။ `File` ဖျက်ဆီးသည့်အခါ call ချိတ်ဆက် thread တွင် သာမကုန်ကျစရိတ်မရှိ (zero-allocation) ဖြင့် release လုပ်ပြီး၊ `file_close` နှင့် နှစ်လမ်းသွယ်ဖွဲ့စည်းသည်။ backend များသည် descriptor နှင့် lock state များကို တိုက်ရိုက် မတော့ရင်တက်ခံစီးစေရန် override လုပ်နိုင်သည်။
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`။

`OpenOpt` သည် open options များကို ဖော်ပြသည်: `read`၊ `write`၊ `create`၊ `create_new`၊ `truncate`၊ `append`၊ `direct`၊ `no_cache`၊ `mode` - defaults တွင် permission များ မတောင်းခံပါ၊ `mode` default သည် `0o666`။ backend ၏ `direct` ကို မဖြေရှင်းနိုင်လျှင် open fail ဖြစ်ပြီး silently buffer မလုပ်ရပါ; `no_cache` ကို ignore လုပ်နိုင်သည်။

`SyncMode` သည် `Data`၊ `Barrier`၊ `Full` ဖြစ်ပြီး `Full` သည် အားကောင်းဆုံး; device သက်တူလျှင် ရနိုင်သော အားကောင်းဆုံး flush ကို ဖြတ်သန်းပြီး success ကို report လုပ်မည်။ `Advise` သည် `DontNeed`၊ `Sequential`၊ `Random` ဖြစ်သည်။

`FileStat` တွင် `size`၊ `is_file`၊ `is_dir`၊ `mtime_ns` ပါဝင်ပြီး mtime သည် signed nanoseconds ဖြစ်ကာ epoch အောက် ရှိနိုင်သည်။ `DirEntry` တွင် `name`၊ `is_file`၊ `is_dir` ပါဝင်ပြီး `name_str` သည် name သည် non-UTF-8 ဖြစ်လျှင် `None` ပြန်သည်။

`AsDriverFile<D>` သည် `driver` နှင့် `driver_file` များကို expose လုပ်သည်။ `SendFileDriver` သည် `TcpDriver` နှင့် `FsDriver` နှစ်မျိုးလုံးကို လိုအပ်ပြီး `send_file_raw` သည် file range ကို stream handle သို့ ပို့ပြီး transferred byte count ကို ပြန်သည်။

### Stream traits နှင့် scheduling hooks

Stream traits များသည် ownership ကို ရောင်းချပြီး ပြန်လာသော futures များတွင် `Send` constraint မပါဝင်ပါ; `use<..>` သည် borrows များကို တိတိကျကျ capture လုပ်သဖြင့် wrapper types များသည် `.await` ကျော်လွှား၍ `&mut` ကို ထိန်းနိုင်သည်။

`AsyncReadRent` သည် owned buffer သို့ sequential read လုပ်သည်။

- `read` - success တွင် `Ok(n)` သည် `0..=buf_cap()` ကွာခြားချက်တွင် ပါဝင်ပြီး buffer ၏ initialized prefix သည် ထို `n` bytes များဖြစ်သည်; `Ok(0)` သည် input ပြီးဆုံး သို့မဟုတ် capacity မပေးထားကြောင်း ဖော်ပြသည်။
- `read_vec` - element များအကြား sequential write လုပ်ပြီး concatenated buffer တွင် `read` တစ်ကြိမ်သာ လုပ်သည်ဟု ညီမျှသည်။
- `&mut T` သည် auto-forward လုပ်သည်။

`AsyncWriteRent` သည် owned buffer မှ sequential write လုပ်သည်။

- `write` - call တစ်ကြိမ်အတွက် submission တစ်ကြိမ်သာ, short count သည် normal ဖြစ်သည်; `Ok(0)` သည် buffer သည် empty သို့မဟုတ် receiver သည် မ再接受 anymore ဖြစ်ကြောင်း ဖော်ပြသည်။
- `write_vec`၊ `flush`၊ `shutdown`။
- `&mut T` သည် auto-forward လုပ်သည်။

`AsyncReadAtRent` သည် `&self` ဖြင့် offset တွင် read လုပ်ပြီး file cursor ကို မရှေ့ဆက်ဘူး; `&T` နှင့် `&mut T` များလုံး forward လုပ်သည်။

`AsyncWriteAtRent` သည် `&mut self` ဖြင့် offset တွင် write လုပ်ပြီး exclusive ဖြစ်အောင် interleaving ကို ကာကွယ်သည်; `&mut T` forward လုပ်သည်။

`AsyncReadManaged` သည် read-only window ကို lend လုပ်ပြီး byte-by-byte copy ကို ရှောင်ရှားသည်။

- `fill_buf` - ယခု immediate ဖြင့် read လှမ်းနိုင်သော window ကို ပြန်သည်; empty window သည် input ပြီးဆုံးကြောင်း ဖော်ပြသည်; borrow period တွင် stream ကို မပြန်လှမ်းနိုင်။
- `consume` - ယခင် window ၏ head မှ `amt` bytes များကို retire လုပ်သည်; ထို window ၏ length မကျော်လွန်ရ; implementation များသည် truncate သို့မဟုတ် panic လုပ်နိုင်သည်။
- `&mut T` သည် auto-forward လုပ်သည်။

`LocalSpawn` သည် owner core တွင် boxed task တစ်ခုကို enqueue လုပ်သည်; task သည် `Send` မပါဝင်ဘဲ `Rc`၊ `RefCell` စသည်တို့ကဲ့သို့ single-threaded state များကို capture လှမ်းနိုင်သည်; `&T` နှင့် `Rc<T>` forward လုပ်သည်။

`Clock` သည် owner core မှ monotonic nanoseconds ကို ဖတ်ယူသည်; epoch မည်သည့်ဟုန်မှ arbitrary ဖြစ်နိုင်ပြီး ထို clock ၏ readings များသာ နှိုင်းယှဉ်လှမ်းနိုင်သည်; `&T` နှင့် `Rc<T>` forward လုပ်သည်။

`ReclaimHook` သည် loop ၏ low-frequency idle reclamation ကို subscribe လုပ်ပြီး `on_reclaim` သည် `now_ns` ကို ချခံကာ hook မှ ဘယ်လောက် state release လှမည်ကို ဆုံးဖြတ်သည်; method များသည် `&self` ယူပြီး `Rc<dyn ReclaimHook>` ဖြင့် တိုက်ရိုက် register လှမ်းနိုင်သည်; `&T` နှင့် `Rc<T>` forward လုပ်သည်။

### Error များနှင့် Result များ

`BufResult<T, B>` သည် `(io::Result<T>, B)` ဖြစ်ပြီး fail ဖြစ်သော်လည်း buffer ကို တစ်ပါတည်း ပြန်ပေးသည်; `let (res, buf)` ဖြင့် တိုက်ရိုက် destructure လှမ်းနိုင်သည်။

`TraitError` သည် `Io`၊ `Unsupported`၊ `Canceled`၊ `Closed`၊ `InvalidLen { len, cap }`၊ `InvalidArg` များကို cover လုပ်ပြီး `io::Error` သို့ convert လှမ်းနိုင်သည်: `Io` သည် as-is pass-through, အခြား variants များသည် `Unsupported`၊ `Interrupted`၊ `BrokenPipe`၊ `InvalidData`၊ `InvalidInput` တို့သို့ အသီးသီး map လုပ်သည်။

`assert_size!` သည် compile-time တွင် byte size ကို ပိတ်ဆို့သည်: `assert_size!(T, 64)` သည် 64 နှင့် ညီမျှရမည်, `assert_size!(T <= 24)` သည် 24 ကို ကျော်လွန်ခြင်းကိုသာ prohibit လုပ်သည်။

`assert_align!` သည် compile-time တွင် alignment ကို ပိတ်ဆို့သည်: `assert_align!(T, 64)` သည် alignment 64 bytes နှင့် တိတိကျကျ ညီရမည်ဟု လိုအပ်သည်။
