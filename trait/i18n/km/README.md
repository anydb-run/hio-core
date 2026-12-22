[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

ស្រទាប់កិច្ចសន្យាសុទ្ធសាធនៃ runtime hio ដែលគ្របដណ្តប់ការផ្ទេរ buffer, scatter-gather, ការដាក់ datagram ជាក្រុម, តូប៉ូឡូហ្ស៊ីហាដវែរ, ការដាស់ឆ្លងស្នូល និងចំណុចប្រទាក់ platform, protocol និង file driver។

system call បែបបញ្ចប់នៅខណៈកំពុងដំណើរការនៅតែត្រូវកាន់ buffer ដូច្នេះ `IoBuf` បំបែក buffer ជា owner token និងអាសយដ្ឋាន ព្រមទាំងប្រវែងដែល kernel ត្រូវការ ហើយបន្ទាប់ពីការហៅត្រឡប់មកវិញ ទើបស្ដារឡើងវិញដោយ token។

token ដែលមានប្លង់ដូចគ្នា កែសរសេរ heap buffer ដើមដោយផ្ទាល់ ការបំបែក និងការស្ដារឡើងវិញមិនបង្កើតការបែងចែកបន្ថែម; ពេលប្លង់ token ខុសគ្នា ត្រូវប្តូរទៅតារាង token ដាច់ដោយឡែក ហើយពេលលាតត្រដាង ស្ដារធាតុដែលបានបំបែករួចឡើងវិញ។

## លក្ខណៈសំខាន់

- គ្មានភាពអាស្រ័យខាងក្រៅ៖ តែ standard library ប៉ុណ្ណោះ error និង diagnostic សរសេរដោយដៃ សម្រាប់ស្រទាប់ខាងលើផ្ទេរបន្តដោយតម្លាភាព។
- buffer តែមួយគ្មានការបែងចែកបន្ថែម៖ ការបំបែក `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` និង fixed-length frame កំណត់ដោយខ្លួនឯង គ្រាន់តែផ្ទេរកម្មសិទ្ធិ។
- ការកែសរសេរកុងតឺន័រនៅនឹងកន្លែង៖ `Vec<B>` និង `Box<[B]>` កែសរសេរ heap buffer ដើមដោយផ្ទាល់ ពេល token និងធាតុមានប្លង់ដូចគ្នា ហើយប្លង់ខុសគ្នាទើបបែងចែកតារាង token ដាច់ដោយឡែក; ការលាតត្រដាងដោយ panic កណ្តាលការបំបែកនឹងស្ដារ token ដែលបានបង្កើតរួច ហើយមិនលេចធាតុ។
- គ្មានសាខា platform៖ មិនមាន conditional compilation តាម platform ណាមួយ ការស្ទាបស្ទង់ ការភ្ជាប់ស្នូល និងការដាស់ អនុវត្តដោយ backend ប្រព័ន្ធនីមួយៗ។
- ការនាំចេញផ្លូវតែមួយ៖ ប្រភេទសាធារណៈទាំងអស់នាំចូលដោយផ្ទាល់ពី root crate ឧទាហរណ៍ `hio_trait::UdpBatch`។
- assertion ប្លង់នៅពេល compile៖ `assert_size!` និង `assert_align!` ប្រើដើម្បីកំណត់ទំហំ byte និង alignment នៃរចនាសម្ព័ន្ធសំខាន់។

## ការប្រើប្រាស់ និងចំណុចប្រទាក់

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

ការបង្ហាញពេញលេញសូមមើល [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs)។

## ចំណុចប្រទាក់

trait buffer, scatter-gather និង batching សុទ្ធតែ `unsafe`៖ impl ត្រូវធានាអាសយដ្ឋានមានស្ថិរភាពក្នុងអំឡុងពេល borrow ហើយ token កាន់កម្មសិទ្ធិ allocation ពេញលេញ។

### ការផ្ទេរ buffer

`IoBuf` ជា read-only buffer។

- `as_init`៖ initialized prefix។
- `buf_ptr` / `buf_len` / `is_empty`៖ អាសយដ្ឋាន ប្រវែង និងការពិនិត្យទទេនៃ prefix។
- `into_raw`៖ បំបែកទៅជា owner token, អាសយដ្ឋាន និងប្រវែង។
- `from_raw`៖ ស្ដារ buffer ពី token ហើយទទួល token ដែលបានបង្កើតដោយផ្លូវបំបែកអាន និងសរសេរទាំងពីរ។

`IoBufMut` ជា writable buffer ដែលស្នងពី `IoBuf` និង `SetLen`។

- `as_uninit`៖ uninitialized view នៃសមត្ថភាពទាំងមូល។
- `buf_mut_ptr` / `buf_cap`៖ អាសយដ្ឋានដែលអាចសរសេរ និងសមត្ថភាពសរុប។
- `into_raw_mut`៖ បំបែកជា token, អាសយដ្ឋានដែលអាចសរសេរ និងសមត្ថភាពទាំងមូល។

`SetLen` កែប្រវែង initialized ដែលអាចមើលឃើញ។

- `set_len`៖ ប្រវែងថ្មីមិនត្រូវលើសសមត្ថភាព byte ខាងក្រោមត្រូវ initialized; buffer ដែលគ្មានសមត្ថភាពនៅសល់ រក្សាទាំងមូលជាមើលឃើញ។

`IoBuf` អនុវត្តលើ `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` និង `&'static str`; `IoBufMut` និង `SetLen` អនុវត្តតែលើបីប្រភេទដំបូង។

### Scatter-gather

`IoSliceRaw` និង `IoSliceMutRaw` ជា entry `#[repr(C)]` ដែលត្រូវគ្នានឹង `iovec` ហើយនីមួយៗផ្ដល់ constant entry ទទេ `EMPTY`; ប្លង់ `WSABUF` ខុសគ្នា ត្រូវបម្លែងทีละ field។

`IoVecBuf` ជា vector buffer អានតែ។

- `vec_len` / `total_len`៖ ចំនួនធាតុ និងផលបូកប្រវែង initialized។
- `into_raw_vec`៖ សរសេរ `min(vec_len, dst_li.len())` entry ហើយត្រឡប់ចំនួនដែលបានសរសេរ។
- `from_raw`៖ ស្ដារ container ពី token។

`IoVecBufMut` ជា vector buffer ដែលអាចសរសេរ។

- `vec_len` / `total_cap`៖ ចំនួនធាតុ និងផលបូកសមត្ថភាព។
- `into_raw_mut_vec`៖ សរសេរ `min(vec_len, dst_li.len())` entry ដែលអាចសរសេរ។
- `from_raw`៖ ស្ដារ container ពី token។
- `set_vec_len`៖ បែងចែកប្រវែងសរុបតាមលំដាប់ ធាតុបន្តបន្ទាប់ដាក់សូន្យ។

`[B; N]` ដាក់ token នៅលើ stack; `Vec<B>` និង `Box<[B]>` កែសរសេរនៅនឹងកន្លែង ពេល token និងធាតុមានប្លង់ដូចគ្នា ហើយប្លង់ខុសគ្នាទើបបង្កើតតារាង token ផ្សេង។

### Datagram batching

`UdpBatch` ជា batch datagram ដែលផ្ញើក្នុងការហៅម្តង។

- `batch_len` / `batch_cap`៖ ចំនួន datagram បច្ចុប្បន្ន និងចំនួន slot អតិបរមា។
- `into_raw_batch`៖ សរសេរ payload entry និងអាសយដ្ឋានគោលដៅក្នុងពេលតែមួយ ចំនួនសរសេរយកតម្លៃអប្បបរមានៃ `batch_len`, តារាង payload និងតារាងអាសយដ្ឋាន។
- `from_raw_batch`៖ ស្ដារ batch ពី token។

`UdpBatchMut` ជា batch datagram ដែលទទួលក្នុងការហៅម្តង។

- `batch_len` / `batch_cap`៖ ចំនួន slot និងចំនួន slot អតិបរមា។
- `into_raw_mut_batch`៖ សរសេរ payload entry ដែលអាចសរសេរ។
- `from_raw_mut_batch`៖ ស្ដារ batch ពី token។
- `set_batch_len`៖ អនុវត្ត metadata តាមលំដាប់ slot កន្ទុយដែលមិនបានរាយការណ៍ដាក់សូន្យ មិនផ្លាស់ប្តូរ `batch_len`។

`UdpPktMeta` ជា completion metadata នៃ datagram មួយ។

- `addr`៖ អាសយដ្ឋានប្រភពពេលទទួល ឬអាសយដ្ឋានគោលដៅពេលផ្ញើ។
- `len`៖ ប្រវែង payload។
- `gso_seg`៖ ទំហំ byte នៃ segment ដែលរាយការណ៍ដោយ offload ខាងទទួល មិនមែនចំនួន segment។
- `ecn`៖ ប៊ីត explicit congestion notification នៃ datagram។

### តូប៉ូឡូហ្ស៊ីហាដវែរ និងការភ្ជាប់ស្នូល

`Topology` ពិពណ៌នា logical core ដែល process អាចប្រើ ហើយជ្រើសគោលដៅភ្ជាប់ស្នូលតាមយុទ្ធសាស្ត្រ placement។

- `probe`៖ ស្ទាបស្ទង់ topology ម៉ាស៊ីន។
- `allowed_cpu_li`៖ សំណុំរង core ដែល process អាចដំណើរការ បានឆ្លុះបញ្ចាំងកំហិត container `cpuset` និង `taskset` រួច។
- `select_core_li`៖ ជ្រើសតាម `Placement` រហូតដល់ `cnt` core; បើ `cnt` ជា 0 ឬសំណុំដែលប្រើបានទទេ ត្រឡប់តារាងទទេ។
- `pin_current` / `pin_verify`៖ ភ្ជាប់ thread បច្ចុប្បន្នទៅ core ដែលបានកំណត់ ហើយអានត្រឡប់ដើម្បីផ្ទៀងផ្ទាត់។

`Placement` លំនៀបលំដាប់ `PerfCoreFirst`៖ យក main thread នៃ performance core ទាំងអស់មុន បន្ទាប់មក main thread នៃ efficiency core ចុងក្រោយបំពេញ sibling hyper-thread នៃ core ទាំងពីរប្រភេទ; `Auto` បំពេញ physical core ជាមុន បន្ទាប់មកប្រើ sibling core ដោយមិនបែងចែក core ធំ តូច; `PinList` រក្សាលំដាប់របស់អ្នកហៅ បោះលេខដែលនៅក្រៅសំណុំដែលប្រើបាន លេខស្ទួនរក្សាតែការលេចឡើងដំបូង។

`CpuInfo` កត់ត្រា `id`, `kind` (`Perf` / `Eff`), `numa` និង `smt_group`; thread នៃ physical core ជាមួយគ្នាចែករំលែក `smt_group`។ `CoreId` និង `NumaId` ជាប្រភេទសញ្ញាសម្គាល់ដែលត្រូវគ្នា។

### ការដាស់ឆ្លងស្នូល និង ticket បំផ្លាញ

core នីមួយៗកាន់កាប់តែខ្លួនឯងនូវស្ថានភាព task `!Send` ស្នូលផ្សេង និង thread ខាងក្រៅមិនអាចបញ្ចេញវាបាន។ `DropTicket` គ្រាន់តែផ្ញើ pointer និង function បញ្ចេញរបស់វាត្រឡប់ទៅ core ដែលបានបង្កើត ហើយ thread នៃ core នោះអនុវត្ត។

- `RemoteWake`៖ `wake` រំខាន event loop នៃ core គោលដៅ; `wake_from_core` លំនៀបលំដាប់បញ្ជូនបន្តទៅ `wake` backend អាច specialize ដើរផ្លូវផ្ញើដោយផ្ទាល់។
- `DropReturn::send_ticket`៖ producer បោះ ticket ត្រឡប់ទៅ core គោលដៅ; ពេលបរាជ័យយក ticket មកវិញ អាចព្យាយាមឡើងវិញ ឬទុករហូត core ម្ចាស់អាចទៅដល់ហើយបញ្ចេញ។
- `WakeSink`៖ queue ticket ខាង core គោលដៅ, `drop_return` យក handle producer, `drain_ticket_li` អនុវត្តម្តងមួយៗ ហើយត្រឡប់ចំនួន, `has_pending` សម្រាប់ main loop វិនិច្ឆ័យថាត្រូវបញ្ចេញឬអត់; closure ត្រូវអនុវត្ត ឬកាន់ ticket បើបោះចោលនឹងលេច allocation ដែលវាការពារ។
- `DropTicket`៖ `new` មិនមានសុវត្ថិភាព wrapper សម្រាប់ pointer និង release function, `exec_on_owner` អនុវត្តនៅ core ម្ចាស់; មិនមែន `Copy` មិនមែន `Drop` ទេ ticket តែមួយមិនអាចអនុវត្តពីរដងបាន ការបោះចោលគឺជាការលេចច្បាស់ មិនមែនបញ្ចេញស្ងាត់នៅ thread ខុសទេ។

### Platform និងបណ្តាញសាធារណៈ

`Platform` ជ្រើស backend ម្តង ភ្ជាប់ `Topo`, `Wake` និង `Driver`។

- `probe_topo`៖ ស្ទាបស្ទង់ topology ហាដវែរ។
- `new_driver`៖ បង្កើត event loop driver និង wake handle តាម `DriverCfg` driver ត្រឡប់ជា `Rc` ហើយនៅក្នុង thread ដែលបានបង្កើតវា។

`IoDriver` ជំរុញដោយ thread ស្នូលតែមួយ។

- `flush_submit`៖ ដាក់ស្នើ operation ដែលបានតម្រង់ជួរ ត្រឡប់ចំនួនដែលបានផ្ដល់ទៅ kernel; ចំនួនដាក់ស្នើក្នុងមួយជុំកំណត់ដោយ `submit_all`។
- `submit_wait`៖ ដាក់ស្នើមុន ហើយរង់ចាំបញ្ចប់; `None Wilcox` រង់ចាំរហូតបញ្ចប់ ដាស់ ឬ signal; `Some` កំណត់រយៈពេលរង់ចាំ។
- `reclaim_idle`៖ hook ប្រមូលទំនេរ ប្រហែលម្តងក្នុងមួយវិនាទី លំនៀបលំដាប់គឺអនុវត្តទទេ។
- `local_wake`៖ ទទួល wake handle នៃ loop នោះ។

`DriverCfg` ពិពណ៌នាសមត្ថភាព ring ប្រើបានឆ្លង backend។

- លំនៀបលំដាប់ `sq_cap` គឺ 256, `cq_mult` គឺ 2, `fixed_fd_cap` គឺ 0, `submit_all` គឺ `true`។
- `cq_mult` ជាពហុគុណនៃ completion queue ធៀបនឹង submission queue ធំជាង 1 អាចស្រូបយក completion ដែលមកដល់ពេល loop មមាញឹក។
- ពេល `fixed_fd_cap` ជា 0 បិទការចុះបញ្ជី fixed descriptor backend ត្រឡប់ទៅដាក់ស្នើ descriptor តាម operation នីមួយៗ។
- ពេល `submit_all` ពិត ដាក់ស្នើ operation ដែលតម្រង់ជួរទាំងអស់ក្នុងមួយជុំ បើមិនដូច្នេះដាក់ស្នើជាក្រុម។

`NetDriver` នៅលើ `IoDriver` គ្រាន់តែកំណត់ handle និង buffer pool។

- associated type៖ `UnboundSock` ដែលអាចផ្លាស់ទីឆ្លង thread, `Sock` និង `BufPool` ដែល driver កាន់កាប់, និង `ManagedBuf` ដែលយកចេញពី pool។
- `sock_open` / `sock_adopt`៖ មុននេះបើក និងកំណត់ handle ដែលមិនបានចុះបញ្ជីនៅ thread ដែល driver ស្ថិតនៅ ហើយ `UnboundSock` ដែលត្រឡប់អាចផ្លាស់ទីឆ្លង thread; ក្រោយមកទទួល handle នៅ thread core គោលដៅ ហើយ handle នីមួយៗទទួលតែម្តង។
- `sock_from_std_tcp` / `sock_from_std_udp`៖ ទទួល handle standard library ដែលបានភ្ជាប់ ឬបាន bind រួច ដោយមិនបើក descriptor ឡើងវិញ។
- `buf_pool_new`៖ បង្កើត buffer pool ដែលមាន `buf_cap` buffer ទំហំ `buf_len` byte។
- `sock_close`៖ បិទ handle ហើយបញ្ចប់បន្ទាប់ពី kernel បញ្ចេញ descriptor។
- `sock_drop`៖ កិច្ចសន្យាការបំផ្លាញដែលដំណើរការស៊ីងក្រូន ដោយតាមលំនាំដើមនឹងបោះបង់ handle ដោយផ្ទាល់។ ការបំផ្លាញស្រទាប់ខាងលើប្រើវាដើម្បីរំដោះធនធានក្នុង thread ដែលហៅ ដោយគ្មានការបែងចែកអង្គចងចាំ ដោយមិនដាក់ភារកិច្ចក្នុងជួររង់ចាំ និងមិនទាមទារឱ្យរង្វង់ព្រឹត្តិការណ៍កំពុងដំណើរការផងដែរ។ ផ្នែក backend អាច override វាដើម្បីបញ្ជូនតារាងចុះបញ្ជី ឬស្ល៊ូតភាពរួចជាស្រេចត្រឡប់វិញភ្លាមៗ។

`Domain` ជា `V4` / `V6` ហើយ `from_addr` យក family ពីអាសយដ្ឋាន។ `SockType` ជា `Stream` / `Dgram`។ `SockCfg` ពិពណ៌នាជម្រើសពេលបើក៖ `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` និង `v6_only`, លំនៀបលំដាប់បិទទាំងអស់ ឬ `None`, កំណត់ដោយប្រព័ន្ធ។

### Protocol orthogonal និង file driver

`TcpDriver` ផ្ដល់ operation byte stream នៅលើ `NetDriver`។

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`។
- `tcp_accept_unbound`៖ ត្រឡប់ handle ដែលមិនបានចុះបញ្ជី និងអាសយដ្ឋាន peer, handle ក្រោយមកទទួលដោយ `sock_adopt`។
- `tcp_connect` / `tcp_connect_with`៖ ក្រោយមកអាចផ្ទុក payload ដំបូងក្នុង handshake; backend ដែលមិនអាចផ្ទុកបាននឹងផ្ញើបន្ទាប់ពីតភ្ជាប់រួច។
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`៖ ចុងក្រោយយក `ManagedBuf` ដោយផ្ទាល់ពី pool ដោយមិនត្រឡប់ចំនួន byte ទៀត។
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`៖ ពេល zero-copy មិនអាចប្រើបាន ត្រឡប់ទៅការផ្ញើធម្មតា ត្រឡប់ចំនួន byte ដែលបានផ្ដល់ទៅ kernel មិនសន្យាថាមិនបានចម្លង។
- `tcp_shutdown`៖ បិទពាក់កណ្តាល ឬបិទទាំងស្រុងតាម `Shutdown`។

`AsDriverSock<D>` បង្ហាញ driver និង handle ពី wrapper socket៖ `driver` ត្រឡប់ `&Rc<D>`, `driver_sock` ត្រឡប់ `&D::Sock`។

`KtlsKey` រក្សាទុកសម្ភារៈ key សម្រាប់ kernel TLS offload៖ `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` និង `seq`; `key_slice` / `iv_slice` ត្រឡប់តែ byte មានប្រសិទ្ធភាព; `Debug` លាក់ key; destructor ប្រើ volatile write សម្អាតទៅសូន្យ។ `KtlsVersion` ជា `Tls12` / `Tls13`, `KtlsCipher` ជា `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`។

`AsKtlsFd` ផ្ដល់ offload ជាជម្រើស៖ លំនៀបលំដាប់ `ktls_raw_fd` ត្រឡប់ `None`, `install_ktls` ត្រឡប់មិនគាំទ្រ, `&T` និង `&mut T` បញ្ជូនបន្តដោយស្វ័យប្រវត្តិ។

`UdpDriver` ផ្ដល់ផ្លូវ asynchronous និង non-blocking ក្នុងពេលតែមួយ។

- `udp_bind` / `udp_connect` / `udp_local_addr`; បន្ទាប់ពីភ្ជាប់អាចប្រើការហៅ datagram ដែលបានតភ្ជាប់ថោកជាង។
- `set_gro` / `gso_max_seg` / `set_tos_ecn`៖ backend អាចទទួលយកហើយមិនអើពើ; `gso_max_seg` ជាចំនួន byte payload ក្នុងមួយ segment, 1 មានន័យថាមិនអាចប្រើ។
- `udp_recv_from` / `udp_send_to`៖ datagram តែមួយ។
- `udp_recv_batch` / `udp_send_batch`៖ ត្រឡប់ចំនួន datagram មិនមែនចំនួន byte។
- `udp_send_gso`៖ កាត់តាម `seg_size` ជា segment បន្តបន្ទាប់ ត្រឡប់ចំនួន byte payload សរុប មិនមែនចំនួន segment។
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`៖ ព្យាយាមតែម្តង ត្រឡប់ `None` តែពេល `WouldBlock` ឬ `EAGAIN`។

`UdsDriver` ប្រើ path ដើម្បីបង្រួម local stream។

- `uds_bind`៖ បង្កើត និង bind handle សម្រាប់ស្តាប់ ដែល driver កាន់កាប់ដោយផ្ទាល់។
- `uds_listen` / `uds_accept_unbound` / `uds_connect`។
- `uds_recv` / `uds_send` / `uds_shutdown`។
- `UdsHandlePassDriver`：ផ្ញើ និងទទួលបញ្ជី handle ប្រព័ន្ធទីបីជាមួយសារ ជាអ័តមិក។

`WatchDriver` និង `MountWatchDriver` រួមបញ្ចូលការតាមដានប្រព័ន្ធ និងការផ្លាស់ប្តូរការភ្ជាប់វ៉ុល ចូលក្នុងវដ្តព្រឹត្តិការណ៍តែមួយ។

- `WatchDriver`：`dir_watch_open`/`dir_watch_next`/`dir_watch_close`，`proc_wait_exit` និង `raw_fd_wait`។
- `MountWatchDriver`：`mount_watch_open`/`mount_watch_next`/`mount_watch_close` និង `mount_list`（`Mounted`/`Unmounted`/`Remounted`/`Overflow`）។

`ProcSpawnDriver` និង `TtyDriver` ផ្តល់កិច្ចសន្យាសម្រាប់ការបង្កើតដំណើរការឆ្លងប្រព័ន្ធទីបី និងរបៀប terminal ក្នុងនោះ `ProcSignal` រួមមាន `Interrupt`，`Terminate`，`Kill`，`Suspend` និង `Resume`។

`FsDriver` ផ្ដល់ operation file និង directory នៅលើ `IoDriver`។

- `direct_supported`៖ លំនៀបលំដាប់ `false`; ពេលពិត អ្នកហៅទើបព្យាយាម `OpenOpt::direct`។
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`។
- `file_close`៖ ប្រើប្រាស់ handle ហើយបន្ទាប់ពីបិទ ការប្រើម្តងទៀតគឺជា compile error។
- `file_drop`៖ កិច្ចសន្យាការបំផ្លាញដែលដំណើរការស៊ីងក្រូន ដោយតាមលំនាំដើមនឹងបោះបង់ handle ដោយផ្ទាល់។ នៅពេល `File` ត្រូវបានបំផ្លាញ វានឹងប្រើវាដើម្បីរំដោះធនធានក្នុង thread ដែលហៅ ដោយគ្មានការបែងចែកអង្គចងចាំ ហើយបង្កើតជាផ្លូវពីរជាមួយ `file_close`។ ផ្នែក backend អាច override វាដើម្បីបញ្ជូន descriptor និងស្ថានភាពចាក់សោត្រឡប់វិញជាស៊ីងក្រូន។
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`។

`OpenOpt` ពិពណ៌នាជម្រើសបើក៖ `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` និង `mode`, លំនៀបលំដាប់មិនស្នើសុំសិទ្ធិណាមួយ, `mode` លំនៀបលំដាប់ `0o666`។ ពេល backend មិនអាចបំពេញ `direct` ការបើកនឹងបរាជ័យ ដោយមិន batching ស្ងាត់; `no_cache` អាចត្រូវបានមិនអើពើ។

`SyncMode` ជា `Data`, `Barrier` និង `Full`, ក្រោយមកទៀតខ្លាំងបំផុត; ពេលឧបករណ៍ខ្សោយជាង អនុវត្តការ flush ខ្លាំងបំផុតដែលអាចធ្វើបាន ហើយរាយការណ៍ជោគជ័យ។ `Advise` ជា `DontNeed`, `Sequential` និង `Random`។

`FileStat` មាន `size`, `is_file`, `is_dir` និង `mtime_ns`, ពេលកែប្រែជា signed nanosecond អាចមុន epoch។ `DirEntry` មាន `name`, `is_file` និង `is_dir`, `name_str` ត្រឡប់ `None` ពេលឈ្មោះមិនមែន UTF-8។

`AsDriverFile<D>` បង្ហាញ `driver` និង `driver_file`។ `SendFileDriver` តម្រូវឱ្យមានទាំង `TcpDriver` និង `FsDriver`, `send_file_raw` ផ្ញើជួរ file ទៅ stream handle ហើយត្រឡប់ចំនួន byte ដែលបានផ្ទេរ។

### Stream trait និង scheduling hook

stream trait គ្រាន់តែខ្ចីកម្មសិទ្ធិ, future ដែលត្រឡប់ទាំងអស់មិនមាន constraint `Send`, `use<..>` ចាប់យក borrowing យ៉ាងជាក់លាក់ ដូច្នេះ wrapper type អាចកាន់ `&mut` ឆ្លងកាត់ `.await`។

`AsyncReadRent` អានតាមលំដាប់ទៅ buffer ផ្ទាល់ខ្លួន។

- `read`៖ ពេលជោគជ័យ `Ok(n)` ស្ថិតក្នុង `0..=buf_cap()` ហើយ buffer មាន `n` byte ទាំងនេះជា initialized prefix; `Ok(0)` មានន័យថាចប់ input ឬមិនបានផ្ដល់ capacity។
- `read_vec`៖ សរសេរឆ្លងធាតុតាមលំដាប់ ស្មើនឹងអនុវត្ត `read` ម្តងលើ buffer ដែលបានតភ្ជាប់គ្នា។
- `&mut T` បញ្ជូនបន្តដោយស្វ័យប្រវត្តិ។

`AsyncWriteRent` សរសេរចេញតាមលំដាប់ពី buffer ផ្ទាល់ខ្លួន។

- `write`៖ ការហៅម្តងដាក់ស្នើច្រើនបំផុតម្តង, short count ធម្មតា; `Ok(0)` មានន័យថា buffer ទទេ ឬភាគីទទួលមិនទទួលយកទៀត។
- `write_vec`, `flush`, `shutdown`។
- `&mut T` បញ្ជូនបន្តដោយស្វ័យប្រវត្តិ។

`AsyncReadAtRent` អាននៅ offset ដោយប្រើ `&self` ដោយមិនរុញ file cursor; ទាំង `&T` និង `&mut T` បញ្ជូនបន្ត។

`AsyncWriteAtRent` សរសេរនៅ offset ដោយប្រើ `&mut self` កាន់កាប់ផ្ដាច់មុខដើម្បីជៀសវាងការជាន់គ្នា; `&mut T` បញ្ជូនបន្ត។

`AsyncReadManaged` ខ្ចី window អានតែ ដើម្បីជៀសវាងចម្លងម្តងមួយ byte។

- `fill_buf`៖ ត្រឡប់ window ដែលអានបានភ្លាម, window ទទេមានន័យថាចប់ input, ក្នុងអំឡុងពេលខ្ចី stream មិនអាចផ្លាស់ទីទៀត។
- `consume`៖ ដក `amt` byte ចេញពីក្បាល window មុន; មិនត្រូវលើសប្រវែង window នោះ, implementation អាច truncate ឬ panic។
- `&mut T` បញ្ជូនបន្តដោយស្វ័យប្រវត្តិ។

`LocalSpawn` តម្រង់ជួរ task ក្នុងប្រអប់មួយនៅ core ដែលខ្លួនស្ថិតនៅ, task មិនមាន `Send`, អាចចាប់ `Rc` និង `RefCell` ជាដើមដែលជាស្ថានភាព single-thread; `&T` និង `Rc<T>` បញ្ជូនបន្ត។

`Clock` អាន monotonic nanosecond ពី core ដែលខ្លួនស្ថិតនៅ, ចំណុចចាប់ផ្តើមតាមអំពើចិត្ត, អាចប្រៀបធៀបបានតែជាមួយការអានរបស់ clock តែមួយ; `&T` និង `Rc<T>` បញ្ជូនបន្ត។

`ReclaimHook` ជាវប្បភាពការប្រមូលទំនេរដែលកើតឡើងតិចៗនៃ loop, `on_reclaim` ទទួល `now_ns` ហើយ hook សម្រេចថាបញ្ចេញស្ថានភាពប៉ុន្មាន; method យក `&self`, អាចចុះបញ្ជីដោយផ្ទាល់ជា `Rc<dyn ReclaimHook>`; `&T` និង `Rc<T>` បញ្ជូនបន្ត។

### Error និង result

`BufResult<T, B>` គឺ `(io::Result<T>, B)`, ទោះបរាជ័យក៏ត្រឡប់ buffer មកវិញជាមួយ, អាច destructure ដោយផ្ទាល់ `let (res, buf)`។

`TraitError` គ្របដណ្តប់ `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` និង `InvalidArg`, អាចបម្លែងជា `io::Error`៖ `Io` បញ្ជូនបន្តដូចដើម, វ៉ារ្យ៉ង់ផ្សេងទៀតបម្លែងទៅ `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` និង `InvalidInput` រៀងគ្នា។

`assert_size!` កំណត់ទំហំ byte នៅពេល compile៖ `assert_size!(T, 64)` ស្មើ 64 យ៉ាងជាក់លាក់, `assert_size!(T <= 24)` ហាមតែលើស 24។

`assert_align!` កំណត់ alignment នៅពេល compile៖ `assert_align!(T, 64)` ទាមទារ alignment ស្មើ 64 byte យ៉ាងជាក់លាក់។
