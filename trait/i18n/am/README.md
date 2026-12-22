[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio ራንታይም ውስጥ ያለ ንፁይ ኪዳን ሥርዓት፣ buffer ማስረክብ፣ scatter-gather፣ ዳታ batch ሥራ፣ ሃርድዌር topology፣ ክሮስ-ኮር wake-up፣ እንዲሁም ፕላትፎርም፣ ፕሮቶኮል እና ፋይል driver መገናኛትን ይጠቅላል።

የተሟላ system calls በካታ ወቅት ግን ሰንሰለቱን ገና ማሸማገጥ ይገባቸዋል፣ ስለዚህ `IoBuf` ሰንሰለቱን የባቹ token እና ኒውክሊስ የሚፈልገውን address እና length ወደ ክፍሎች ይካፈላል፤ ጥሪው ከተመልሰ በ token ይመልሳል።

ተመሳሳይ layout ያለው token በቀጥታ ዋናውን heap buffer ይለውጣል፤ ማጭቀጥ እና መመለስ ጥሬ allocation አይፈጥርም፤ token layout ሲተለያይ ግን ነጠላ token table ይጠቀማል፣ እና በመስፋፋት ወቅት ያለፉትን ተከፋፍሎች ይመልሳል።

## ዋና ጠቋሚ ባህሪዎች

- ነጻ external dependencies የሉም፦ ስታንዳርድ library ብቻ፣ errors እና diagnostics በእጅ የተጻፉ ሲሆኑ፣ ላይኛው layer ለግልጽ forwarding ይሰጣሉ።
- ሙሉ single buffer ጋር ነጻ extra allocation፦ `Vec<u8>`፣ `Box<[u8]>`፣ `Box<[u8; N]>`፣ `String` እና ተዛጒ fixed-length frame ማጭቀጥ ባቹን ብቻ ያስተላለፋል።
- containers በቦታው ላይ ይለዋወጣሉ፦ `Vec<B>` እና `Box<[B]>` token ከelement ጋር ተመሳሳይ layout ሲኖር ዋናውን heap buffer በቀጥታ ይለውጣል፣ የተለያየ layout ግን ነጠላ token table ይይዛል፤ ማጭቀጥ በሚመሰረት ወቅት panic expansion ያለፉትን tokens ይመልሳል፣ elements አይፈስስም።
- ነጻ platform branches፦ ምንም platform conditional compilation አይገኝም፣ probing፣ core binding እና wake-up በእያንዳንዱ system backend ይተግበራሉ።
- ሙሉ single-path export፦ ሁሉም public types በቀጥታ ከcrate root ይገባሉ፣ ለምሳሌ `hio_trait::UdpBatch`።
- compile-time layout ግላጽ-መረጃዎች፦ `assert_size!` እና `assert_align!` ዋና structures ባት-ሳይዝ እና alignment ለማጥበቅ ይጠቀማሉ።

## ጥቅም እና መገናኛ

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

ሙሉ demo ለማየት [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs) ይመልከቱ።

## መገናኛ

buffer፣ scatter-gather እና batch traits ሁሉ `unsafe` ናቸው፦ implementers address በborrow ወቅት ገለጽ ሁኔታ ይሁን እና token በሙሉ allocation ባቹ ይሸፍናል ያሳዩ ነው።

### Buffer ማስረክብ

`IoBuf` የማጣመር-ለብቻ buffer።

- `as_init`፦ የተሰራ prefix።
- `buf_ptr` / `buf_len` / `is_empty`፦ prefix address፣ length እና ክፍት-ነት ግምት።
- `into_raw`፦ ወደ ባቹ token፣ address እና length ለመከፋፈል።
- `from_raw`፦ ከtoken buffer ማምልስ፣ የጻፊያ-መነበያ እና የመነበያ-ብቻ ማጭቀጥ መንገዶች ከተፈጠሩ tokensን ይቀበላል።

`IoBufMut` ጻፊያ buffer፣ `IoBuf` እና `SetLen` ይወረሳል።

- `as_uninit`፦ ሙሉ capacity ያለው uninit view።
- `buf_mut_ptr` / `buf_cap`፦ ጻፊያ address እና ጠቅላላ capacity።
- `into_raw_mut`፦ ወደ token፣ ጻፊያ address እና ሙሉ capacity ለመከፋፈል።

`SetLen` የታየ የተሰራ length ያስተካክላል።

- `set_len`፦ አዲስ length capacity ከሚበልጥ የለ፣ ከዚያ በታች ያሉ bytes የተሰሩ መሆን አለባቸው፤ ወጥ-በቃ capacity የለሽ buffer ሙሉ view ይጠበቃል።

`IoBuf` በ `Vec<u8>`፣ `Box<[u8]>`፣ `Box<[u8; N]>`፣ `String`፣ `&'static [u8]` እና `&'static str` ላይ ተግባራዊ ነው፤ `IoBufMut` እና `SetLen` ግን በመጀመሪያ ሶስቱ ብቻ።

### Scatter-Gather

`IoSliceRaw` እና `IoSliceMutRaw` የተዛመዱ `iovec` `#[repr(C)]` table ክፍሎች ሲሆኑ፣ እያንዳንዱ ባዶ entry ቋሚ `EMPTY` ይሰጣል፤ `WSABUF` layout የተለያዩ ስለሆኑ የገለባ-ገለባ conversion ያስፈልጋቸዋል።

`IoVecBuf` የማጣመር-ለብቻ buffer vector።

- `vec_len` / `total_len`፦ element ብዛት እና የተሰሩ length ጠቅላላ ድምር።
- `into_raw_vec`፦ `min(vec_len, dst_li.len())` entries ይጻፋል፣ የጻፈውን ቁጥር ይመልሳል።
- `from_raw`፦ ከtoken container ማምልስ።

`IoVecBufMut` ጻፊያ buffer vector።

- `vec_len` / `total_cap`፦ element ብዛት እና capacity ጠቅላላ ድምር።
- `into_raw_mut_vec`፦ `min(vec_len, dst_li.len())` ጻፊያ entries ይጻፋል።
- `from_raw`፦ ከtoken container ማምልስ።
- `set_vec_len`፦ ጠቅላላ length በስርዓት ይመድባል፣ ከዚያ በኋላ ያሉ elements ዜሮ ይሆናሉ።

`[B; N]` token በstack ላይ ይጫናል፤ `Vec<B>` እና `Box<[B]>` token ከelement ጋር ተመሳሳይ layout ሲኖር በቦታው ላይ ይለዋወጣሉ፣ የተለያየ layout ግን ነጠላ token table ይገነባል።

### ዳታ Batch ሥራ

`UdpBatch` ነጠላ-ጥሪ ለማስላቀቅ የተዘጋጀ datagram batch።

- `batch_len` / `batch_cap`፦ ሁለቅ datagram ቁጥር እና ከፍተኛ slot ቁጥር።
- `into_raw_batch`፦ payload entries እና destination addresses ሁሉን በአንድ ጊዜ ይጻፋል፤ የጻፈውን ቁጥር `batch_len`፣ payload table እና address table ሶስቱኛው ዝቅተኛ ይወስዳል።
- `from_raw_batch`፦ ከtoken batch ማምልስ።

`UdpBatchMut` ነጠላ-ጥሪ ለመተግበር የተዘጋጀ datagram batch።

- `batch_len` / `batch_cap`፦ slot ቁጥር እና ከፍተኛ slot ቁጥር።
- `into_raw_mut_batch`፦ ጻፊያ payload entries ይጻፋል።
- `from_raw_mut_batch`፦ ከtoken batch ማምልስ።
- `set_batch_len`፦ metadata በስርዓት ይተግባራል፣ ያልተገለጹ trailing slots ዜሮ ይሆናሉ፣ `batch_len` አይቀይርም።

`UdpPktMeta` ነጠላ datagram ሙሉ-ነት metadata።

- `addr`፦ መተግበሪያ ወቅት source address ወይም ማስላቀቅ ወቅት destination address።
- `len`፦ payload length።
- `gso_seg`፦ መተግበሪያ-ጎን offload የገለጸው segment byte ሳይዝ፣ segment ቁጥር አይደለም።
- `ecn`፦ datagram explicit congestion notification bit።

### ሃርድዌር Topology እና Core Binding

`Topology` ፕሮግራሙ ሊጠቀምባቸው የሚችሉ logical cores ይገልጻል፣ እና በplacement ፓላይ-ስትራቴጂ መሠረት binding ዓላማዎችን ይመርጣል።

- `probe`፦ ከባዶ topology መፈተሽ።
- `allowed_cpu_li`፦ ፕሮግራሙ ሊሠራቸው የሚችላቸውን core subsets፣ container `cpuset` እና `taskset` ገደቦችን ይገልጻል።
- `select_core_li`፦ በ `Placement` መሠረት ከ `cnt` አልባ cores ይመረጣሉ፤ `cnt` 0 ሲሆን ወይም available set ባዶ ሲሆን ባዶ table ይመልሳል።
- `pin_current` / `pin_verify`፦ ሁለቅ threadን ወደ ውሳኔ core ለመያዝ፣ እና read-back ማረጋገጥ።

`Placement` ዋና-ሁኔታ `PerfCoreFirst`፦ በመጀመሪያ ሁሉንም performance core main threads ይነካል፣ ከዚያ efficiency core main threads፣ በመጨረሻ ሁለቱም core SMT siblings ይሟል። `Auto` በመጀመሪያ physical cores ይሟል ከዚያ sibling cores፣ ግዛት-ትንሽ ልዩነት የለም፤ `PinList` ጠሪ order ይጠበቃል፣ available set ውጭ ቁጥሮችን ያጣፍል፣ ተደጋጋሚ ቁጥሮችን የመጀመሪያውን ብቻ ይጠብቃል።

`CpuInfo` `id`፣ `kind` (`Perf` / `Eff`)፣ `numa` እና `smt_group` ይመዘገባል፤ በአንድ physical core ላይ ያሉ threads `smt_group` ይካፈላሉ። `CoreId` እና `NumaId` የተዛመዱ identifier types ናቸው።

### ክሮስ-ኮር Wake-up እና Drop Ticket

እያንዳንዱ core ራሱን ያለውን `!Send` task state በባላጋብቻ ይይዛል፣ ክሮስ-ኮር እና external threads ማንም ማስፈታት አይችልም። `DropTicket` pointer ከ free function ጋር ወደ ፈጣሪ core ብቻ ይመልሳል፣ በግልጽ core thread ይተገበራል።

- `RemoteWake`፦ `wake` target core event loop ይቆራል፤ `wake_from_core` በዋና-ሁኔታ ወደ `wake` ያስተላለፋል፣ backend ከቀጥታ መንገድ ለመተግበር ሊገልጥ ይችላል።
- `DropReturn::send_ticket`፦ producer ticketን ወደ target core ይመልሳል፤ ሲጎዳ ticketን ይተነትዋል፣ ለማፋጰት ወይም owner core ሲደረስ ከዚያ ማስፈጠር ይችላል።
- `WakeSink`፦ target core-ጎን ticket queue፣ `drop_return` producer handle ይውሰዳል፣ `drain_ticket_li` እያንዳንዱን ያስከራል እና ቁጥር ይመልሳል፣ `has_pending` ዋና loop ለመፈተሻ ይጠቀማል፤ closures ticketን መስራት ወይም ማሸማገጥ አለባቸው፣ መተባበብ የተጠበቀውን allocation ይፈሰሳል።
- `DropTicket`፦ የረብሰ `new` pointer ከ free function በኩል ይከፍታል፣ `exec_on_owner` በowner core ይሠራል፤ `Copy` ሳይሆን `Drop`ም፣ አንድ ticket ሁለት ጊዜ መስራት አይችልም፣ መተባበብ ግልጽ leak ነው፣ በየተሳሳተ thread ላይ ተስማሪ free አይደለም።

### ፕላትፎርም እና ጠቅላላ Network

`Platform` ነጠላ backend ይመርጣል፣ `Topo`፣ `Wake` እና `Driver` ያያያዛል።

- `probe_topo`፦ ሃርድዌር topology መፈተሽ።
- `new_driver`፦ በ `DriverCfg` መሠረት event loop driver እና wake handle ይፈጣል፣ driver እንደ `Rc` ይመልሳል እና በፈጣሪው thread ላይ ይቆያል።

`IoDriver` በአንድ-core thread ይሠራል።

- `flush_submit`፦ ተጠባብቀው ያሉ operations ይሠጣል፣ ከኒውክሊስ ወደ ያልፋቸውን ቁጥር ይመልሳል፤ በእያንዳንዱ round ስንት መሥጠር ከ `submit_all` ጋር ይወሰናል።
- `submit_wait`፦ መጀመሪያ ሥጥ ከዚያ ለማጠናቀቅ ይጥበቃል፣ `None` ለማጠናቀቅ፣ wake ወይም signal ይጥበቃል፣ `Some` የመጠበቅን ጊዜ ይገድባል።
- `reclaim_idle`፦ idle reclaim hook፣ በግምት በአንዱ second ለአንዱ፣ ዋና-ሁኔታ ባዶ implementation።
- `local_wake`፦ ይህ loop wake handle ማግኘት።

`DriverCfg` ring capacity ይገልጻል፣ cross-backend ጋር ያጋራል።

- ዋና-ሁኔታ `sq_cap` 256፣ `cq_mult` 2፣ `fixed_fd_cap` 0፣ `submit_all` `true` ነው።
- `cq_mult` completion queue ከsubmission queue ጋር ያለው multiplier፣ ከ 1 ትንሽ ሲሆን loop ሲሠራ በሚመጡ completions ሊመጣ ይችላ
- `fixed_fd_cap` 0 ሲሆን ኤ-ስክሪፐተር ፊክስድ ሪጂስትሬሽን ይጠፋል፣ backend ለእያንዳንዱ operation ኤ-ስክሪፐተር ማስገባት ይመለሳል።
- `submit_all` true ሲሆን በእያንዳንዱ round ሁሉንም ተጠባብቀው ያሉ operations ይሠጣል፣ ካልሆነ በbatch ይሥጣል።

`NetDriver` በ `IoDriver` ላይ handles እና buffer pool ብቻ ይገልጻል።

- associated types፦ ክሮስ-thread ሊገባ የሚችል `UnboundSock`፣ driver ያሸፍነው `Sock` እና `BufPool`፣ ከpool ውስጥ የሚውሰድ `ManagedBuf`።
- `sock_open` / `sock_adopt`፦ መጀመሪያው በdriver ያለው thread ላይ unregistered handle ይከፍታል እና ይሞያል፣ ያለፈው `UnboundSock` ክሮስ-thread ሊገባ ይችላል፤ ካልሆነ በtarget core thread ይወሰዳል፣ እያንዳንዱ handle አንድ ጊዜ ብቻ ይወሰዳል።
- `sock_from_std_tcp` / `sock_from_std_udp`፦ ከstd library ያልፉት connected ወይም bound handles ይወሰዳሉ፣ ሙሉ-ባዶ ኤ-ስክሪፐተር አይከፍቱም።
- `buf_pool_new`፦ `buf_cap` ቁጥር ያላቸው `buf_len` byte buffers pool ይፈጣል።
- `sock_close`፦ handle ይዝጋል፣ ኒውክሊስ ኤ-ስክሪፐተሩ ከፈታ በኋላ ይጠናል።
- `sock_drop`፡ የሴንክሮኑስ ፍጭት ውል፣ በላቀ ሁኔታ ድንበኙን በቀጥታ ይጥቀሳል። የላይ ግድግድ ፍጭት በሚጠራው ገጣጥ ላይ ዜሮ-ክፍፍል ማስገባት ያደርጋል፣ ሠራዎችን በቅጥያ ላይ አይጨምርም፣ የግርማ ዙርም በሥራ ላይ መሆን አያስፈልግም፤ የኋላ ጫጎ ለፍጥነት መመለስ የመዝገብ ሰንጠረዱን ወይም የቅጥያ ቦታዎችን ሊሻር ይችላል።

`Domain` `V4` / `V6` ነው፣ `from_addr` ከaddress family ይሰጣል። `SockType` `Stream` / `Dgram` ነው። `SockCfg` ሲከፈት options ይገልጻል፦ `reuse_addr`፣ `reuse_port`፣ `nodelay`፣ `snd_buf`፣ `rcv_buf` እና `v6_only`፣ በዋና-ሁኔታ ሁሉም off ወይም `None`፣ በsystem ይወሰናል።

### ውስብስብ Protocol እና File Drivers

`TcpDriver` በ `NetDriver` ላይ byte-stream operations ይሰጣል።

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`።
- `tcp_accept_unbound`፦ unregistered handle ከpeer address ጋር ይመልሳል፣ handle ከዚያ በኋላ በ `sock_adopt` ይወሰዳል።
- `tcp_connect` / `tcp_connect_with`፦ ካልሆነ በhandshake ውስጥ የመጀመሪያው payload segment ሊያጓዝ ይችላል፤ ማያጓዝ backend ከconnection ሙሉ በኋላ ይላካል።
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`፦ ጨረሱ በቀጥታ ከpool `ManagedBuf` ይመልሳል፣ ባት-ቁጥር አይመልስም።
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`፦ zero-copy ሲወጣ regular send ይመለሳል፣ ከኒውክሊስ ወደ ያልፉትን bytes ይመልሳል፣ ያልተቀላቀለ መሆኑን አይገልጥም።
- `tcp_shutdown`፦ በ `Shutdown` መሠረት half-close ወይም full-close።

`AsDriverSock<D>` ከsocket wrapper driver እና handle ያሳያል፦ `driver` `&Rc<D>` ይመልሳል፣ `driver_sock` `&D::Sock` ይመልሳል።

`KtlsKey` ከkernel TLS offload የቁልፍ materials ይቀምጣል፦ `version`፣ `cipher`፣ `key`፣ `key_len`፣ `iv`፣ `iv_len`፣ `salt` እና `seq`፤ `key_slice` / `iv_slice` ውጤታማ bytes ብቻ ይመልሳሉ፤ `Debug` ቁልፉ ያደባብላል፤ drop ማጥፊት በvolatile write ዜሮ ይሠራል። `KtlsVersion` `Tls12` / `Tls13`፣ `KtlsCipher` `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305` ነው።

`AsKtlsFd` optional offload ይሰጣል፦ በዋና-ሁኔታ `ktls_raw_fd` `None` ይመልሳል፣ `install_ktls` አይደገፍም ይመልሳል፣ `&T` እና `&mut T` በራስ-ራስ ያስተላለፋሉ።

`UdpDriver` async እና non-blocking ሁለቱንም መንገዶች ይሰጣል።

- `udp_bind` / `udp_connect` / `udp_local_addr`፤ ከconnecting በኋላ ዋጋ-ነኛ connected datagram calls ይገኛሉ።
- `set_gro` / `gso_max_seg` / `set_tos_ecn`፦ backend ማረጋገጥ ከሚችል ወዲያ ያጣፍላል፤ `gso_max_seg` በእያንዳንዱ segment የሚካተቱ payload bytes ናቸው፣ 1 ማለት አይደገፍም ነው።
- `udp_recv_from` / `udp_send_to`፦ ነጠላ datagram።
- `udp_recv_batch` / `udp_send_batch`፦ datagram ቁጥር ይመልሳሉ፣ ባት-ቁጥር አይደለም።
- `udp_send_gso`፦ በ `seg_size` መሠረት ኮ-ጅን-ቱ-ናይ segments ይከፍላል፣ ጠቅላላ payload bytes ይመልሳል፣ segment ቁጥር አይደለም።
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`፦ አንድ ጊዜ ብቻ ይሞክራሉ፣ `WouldBlock` ወይም `EAGAIN` ብቻ `None` ይመልሳሉ።

`UdsDriver` በpath ከባላ-ቦታ streams ይዋሃዳል።

- `uds_bind`፦ listening handle ይፈጣል እና ይያያዛል፣ በቀጥታ በdriver ይታቃል።
- `uds_listen` / `uds_accept_unbound` / `uds_connect`።
- `uds_recv` / `uds_send` / `uds_shutdown`።
- `UdsHandlePassDriver`፡ ከመልእክት ጋር ጠንሳኝ የመጀመሪያ ሐንድል ዝርዝርን ማስተላለፈን ማቀበል።

`WatchDriver` እና `MountWatchDriver` የስርዓት ክትትልንና የድብቅ ማጭበረረሻ ለውጥን ወደ አንድ የፍጻቀት ዘወትረ-ሂደት ያኪበራሉ።

- `WatchDriver`፡ `dir_watch_open`/`dir_watch_next`/`dir_watch_close`፣ `proc_wait_exit` እና `raw_fd_wait`።
- `MountWatchDriver`፡ `mount_watch_open`/`mount_watch_next`/`mount_watch_close` እና `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`)።

`ProcSpawnDriver` እና `TtyDriver` የብዛት-ፕላትፎርም የፕሮሰስ ማዳበርና የቴርሚናል ሁነታ ስምምነት ይሰጣሉ፣ ሙሉ በሙሉ `ProcSignal` `Interrupt`፣ `Terminate`፣ `Kill`፣ `Suspend` እና `Resume`ን ይካተታል።

`FsDriver` በ `IoDriver` ላይ file እና directory operations ይሰጣል።

- `direct_supported`፦ በዋና-ሁኔታ `false`፤ true ሲሆን caller `OpenOpt::direct` ይሞክራል።
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`።
- `file_close`፦ handle ይፍጠራል፣ ከመዝጋት በኋላ መጠቀም compile-time error ነው።
- `file_drop`፡ የሴንክሮኑስ ፍጭት ውል፣ በላቀ ሁኔታ ድንበኙን በቀጥታ ይጥቀሳል። `File` ሲፈራቅ በሚጠራው ገጣጥ ላይ ዜሮ-ክፍፍል ማስገባት ያደርጋል፣ ከ `file_close` ጋር ሁለት-መስመር ይፈጥራል፤ የኋላ ጫጎ በሴንክሮኑስ መልኩ መገለጫዎችንና የቆሻሻ ሁኔታዎችን ለመመለስ ሊሻር ይችላል።
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`።

`OpenOpt` የመክፈት options ይገልጻል፦ `read`፣ `write`፣ `create`፣ `create_new`፣ `truncate`፣ `append`፣ `direct`፣ `no_cache` እና `mode`፣ በዋና-ሁኔታ ምንም permission አይጠይቅም፣ `mode` በዋና-ሁኔታ `0o666`። backend `direct` ሲያጸደው መክፈቱ ይሸካሸቃል፣ በተደጋፋ buffering አይደርስም፤ `no_cache` ሊጣፋ ይችላል።

`SyncMode` `Data`፣ `Barrier` እና `Full` ነው፣ ጨረሱ ከፍተኛ ነው፣ device ያነሰ ሲሆን ዝቅተኛ-ሙሉ flush ይሠራል እና success ይገልጻል። `Advise` `DontNeed`፣ `Sequential` እና `Random` ነው።

`FileStat` `size`፣ `is_file`፣ `is_dir` እና `mtime_ns` ይይዛል፣ modification time signed nanoseconds ነው፣ ከepoch በፊት ሊሆን ይችላል። `DirEntry` `name`፣ `is_file` እና `is_dir` ይይዛል፣ `name_str` name UTF-8 ሳይሆን `None` ይመልሳል።

`AsDriverFile<D>` `driver` እና `driver_file` ያሳያል። `SendFileDriver` `TcpDriver` እና `FsDriver` ሁለቱንም ይጠይቃል፣ `send_file_raw` file range ወደ stream handle ይላካል፣ የተላኩ bytes ይመልሳል።

### Stream Traits እና Scheduling Hooks

stream traits ባቹን ቅጠት ብቻ ይሸግራሉ፣ የሚመለሱ futures `Send` constraint አላቸውም፣ `use<..>` borrows በትክክል ያጣምራል፣ ስለዚህ wrapper types `.await` ይልቅ `&mut` ማሸማገጥ ይችላሉ።

`AsyncReadRent` በስርዓት ወደ ባዶ-ሆነ buffer ይጣብቃል።

- `read`፦ ሲስራ `Ok(n)` በ `0..=buf_cap()` ውስጥ ይገኛል፣ buffer ለዚህ `n` bytes initialized prefix ይኖረዋል፤ `Ok(0)` የinput መጨረሻ ወይም capacity አልተሰጠም ይወክላል።
- `read_vec`፦ ከelements በላይ በስርዓት ይጻፋል፣ ወደ concatenated buffer አንድ ጊዜ `read` ማከናወን ለጠራ-ጠሮ ነው።
- `&mut T` በራስ-ራስ ያስተላለፋል።

`AsyncWriteRent` ከባዶ-ሆነ buffer በስርዓት ይጻፋል።

- `write`፦ አንድ ጥሪ አንድ ጊዜ ብቻ ይሥጣል፣ short count ውጤታማ ነው፤ `Ok(0)` buffer ባዶ መሆኑን ወይም receiver ከዛሬ ሊቀበል መቆመቱን ይወክላል።
- `write_vec`፣ `flush`፣ `shutdown`።
- `&mut T` በራስ-ራስ ያስተላለፋል።

`AsyncReadAtRent` በ `&self` በoffset ይጣብቃል፣ file cursor አይቀጣውም፤ `&T` እና `&mut T` ሁለቱም ያስተላለፋሉ።

`AsyncWriteAtRent` በ `&mut self` በoffset ይጻፋል፣ እንዳይዘበላ እንዲያለጥ ይጠብቃል፤ `&mut T` ያስተላለፋል።

`AsyncReadManaged` የማጣመር-ለብቻ window ይሸግራል፣ byte-by-byte ንባብ ለማስወገድ።

- `fill_buf`፦ ወዲያውኑ የሚነበብ window ይመልሳል፣ ባዶ window የinput መጨረሻ ይወክላል፣ በborrow ወቅት stream አይንቀሳቀስም።
- `consume`፦ ከያለፈው window ጫፍ `amt` bytes ያውጣል፤ ከwindow length በላይ ሊሆን አይችልም፣ implementation ማጭቀጥ ወይም panic ሊሠራ ይችላል።
- `&mut T` በራስ-ራስ ያስተላለፋል።

`LocalSpawn` በራሱ core ላይ boxed task ይጠባብቃል፣ task `Send` አይደለም፣ `Rc` እና `RefCell` ያሉ single-thread state ማጣመር ይችላል፤ `&T` እና `Rc<T>` ያስተላለፋሉ።

`Clock` ከራሱ core monotonically-increasing nanoseconds ይጣብቃል፣ origin ማንኛውም ሊሆን ይችላል፣ በተመሳሳይ clock readings ብቻ ሊነጻጸር ይችላል፤ `&T` እና `Rc<T>` ያስተላለፋሉ።

`ReclaimHook` loop low-frequency idle reclamation ይመዝገባል፣ `on_reclaim` `now_ns` ይቀበላል እና hook ስንት state ማስፈጸም እንደሚገባ ይወስናል፤ methods `&self` ይውሰዳሉ፣ በቀጥታ `Rc<dyn ReclaimHook>` በመጠቀም መመዝገብ ይችላሉ፤ `&T` እና `Rc<T>` ያስተላለፋሉ።

### Errors እና Results

`BufResult<T, B>` `(io::Result<T>, B)` ነው፣ ሲሸፈትም buffer ሲገጥም ይመልሳል፣ በቀጥታ `let (res, buf)` ይበታል።

`TraitError` `Io`፣ `Unsupported`፣ `Canceled`፣ `Closed`፣ `InvalidLen { len, cap }` እና `InvalidArg` ይሸፍናል፣ ወደ `io::Error` ሊቀየር ይችላል፦ `Io` እንደገና ይገኛል፣ ከዚያ ባሉ variants በገለባ-ገለባ ወደ `Unsupported`፣ `Interrupted`፣ `BrokenPipe`፣ `InvalidData` እና `InvalidInput` ይመላላሉ።

`assert_size!` በcompile-time byte size ይጠገናል፦ `assert_size!(T, 64)` በትክክል 64 መሆን ይጠይቃል፣ `assert_size!(T <= 24)` ከ 24 በላይ ብቻ ይከላከላል።

`assert_align!` በcompile-time alignment ይጠገናል፦ `assert_align!(T, 64)` alignment በትክክል 64 bytes መሆን ይጠይቃል።
