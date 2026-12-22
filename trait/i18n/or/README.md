[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

hio runtime ର ଶୁଦ୍ଧ ସଂକଳ୍ପ ସ୍ତର, ଯାହା ବଫର ହସ୍ତାନ୍ତର, scatter-gather, ଡାଟା ବ୍ୟାଚ୍ ପ୍ରକ୍ରିୟାକରଣ, ହାର୍ଡୱେର ଟୋପୋଲୋଜି, କ୍ରସ୍-କୋର୍ ଅବକେକ୍, ଏବଂ ପ୍ଲାଟଫର୍ମ, ପ୍ରୋଟୋକୋଲ୍ ଓ ଫାଇଲ୍ ଡ୍ରାଇଭର ଇଣ୍ଟରଫେସ୍‌କୁ ଆବୃତ୍ତି କରେ।

ସମ୍ପୂର୍ଣ୍ଣ-ପ୍ରକାର ସିଷ୍ଟମ୍ କଲ୍ ଚାଲିଥିବା ସମୟରେ ବଫର ରଖି ରହିବା ଆବଶ୍ୟକ, ତେଣୁ `IoBuf` ବଫରକୁ ମାଲିକୀୟ ତୋକେନ୍ ଏବଂ କର୍ଣେଲ୍‌କୁ ଆବଶ୍ୟକ ଠାବ, ଦୈର୍ଘ୍ୟରେ ଭାଗ କରେ, କଲ୍ ଫେରିବା ପରେ ତୋକେନ୍ ଦ୍ୱାରା ପୁନଃସ୍ଥାପନ କରେ।

ସମାନ layout ତୋକେନ୍ ପ୍ରାଥମିକ heap ବଫରକୁ ସିଧା ହସ୍ତାନ୍ତର କରେ, ବିଭାଜନ ଓ ପୁନଃସ୍ଥାପନରେ ଅତିରିକ୍ତ ବାଟ ଅଲୋକ ହୁଏ ନାହିଁ; ତୋକେନ୍ layout ଭିନ୍ନ ହେଲେ ସ୍ୱତନ୍ତ୍ର ତୋକେନ୍ ଟେବଲ୍ ଯାଏ, ଏବଂ ବିସ୍ତାର ସମୟରେ ପୂର୍ବ-ବିଭାଜିତ ଉପାଦାନ ପୁନଃସ୍ଥାପିତ ହୁଏ।

## ମୂଳ ବୈଶିଷ୍ଟ୍ୟ

- ଶୂନ୍ୟ ବାହ୍ୟ ନିର୍ବଶୀଳତା: ମାତ୍ର ସ୍ଟାଣ୍ଡାର୍ଡ ଲାଇବ୍ରେରୀ, ତ୍ରୁଟି ଓ ନିର୍ଦ୍ଦୋଷତା ହାତ-ଲିଖିତ, ଉପର ସ୍ତର ପାଇଁ ପ୍ରସ୍ତୁତ ଫରୱାର୍ଡିଂ।
- ଏକ ବଫର ଶୂନ୍ୟ ଅତିରିକ୍ତ ବାଟ ଅଲୋକ: `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` ଓ ସ୍ୱ-ନିର୍ଦ୍ଦିଷ୍ଟିତ fixed-length frame ର ବିଭାଜନ ମାତ୍ର ମାଲିକୀୟତା ହସ୍ତାନ୍ତର କରେ।
- କଣ୍ଟେନର୍ in-place ହସ୍ତାନ୍ତର: `Vec<B>` ଓ `Box<[B]>` ତୋକେନ୍ ଓ ଉପାଦାନ ସମାନ layout ହେଲେ ସିଧା ପ୍ରାଥମିକ heap ବଫରକୁ ହସ୍ତାନ୍ତର କରେ, ଭିନ୍ନ layout ହେଲେ ଅଲଗା ତୋକେନ୍ ଟେବଲ୍ ବାଟ ଅଲୋକ କରେ; ବିଭାଜନ ମଧ୍ୟରେ panic unwrap କଲେ ସୃଷ୍ଟି ହୋଇଥିବା ତୋକେନ୍ ପୁନଃସ୍ଥାପିତ ହୁଏ, ଉପାଦାନ leak ହୁଏ ନାହିଁ।
- ଶୂନ୍ୟ ପ୍ଲାଟଫର୍ମ ବ୍ରାଂଚ: କୌଣସି ପ୍ଲାଟଫର୍ମ-ସର୍ତ୍ତମତ compilation ନାହିଁ, probe, core pinning ଓ wakeup ପ୍ରତ୍ୟେକ ସିଷ୍ଟମ୍ backend ରେ ସମ୍ପାଦିତ।
- single-path export: ସମସ୍ତ public type crate root ରୁ ସିଧା import, ଯେପରି `hio_trait::UdpBatch`।
- compile-time layout ଅଭିଯା: `assert_size!` ଓ `assert_align!` ପ୍ରମୁଖ ସଂରଚନାର ବାଇଟ୍ ଆକାର ଓ align ନିର୍ଦ୍ଧାରିତ କରିବା ପାଇଁ ବ୍ୟବହୃତ।

## ବ୍ୟବହାର ଓ ଇଣ୍ଟରଫେସ୍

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

ସମ୍ପୂର୍ଣ୍ଣ ପ୍ରଦର୍ଶନ ଦେଖନ୍ତୁ [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs)।

## ଇଣ୍ଟରଫେସ୍

ବଫର, scatter-gather ଓ ବ୍ୟାଚ୍ ପ୍ରକଳ୍ପଗୁଡ଼ିକ ସମସ୍ତ `unsafe`: ଅବଲମ୍ବନକର୍ତ୍ତା ସୁରକ୍ଷା ଦେବା ଆବଶ୍ୟକ ଠାବ borrow-ସମୟରେ ସ୍ଥିର ରହିବ, ଏବଂ ତୋକେନ୍ ସମ୍ପୂର୍ଣ୍ଣ ମାଲିକୀୟତା ଧାରଣ କରେ।

### ବଫର ହସ୍ତାନ୍ତର

`IoBuf` ପଢ଼ିବା-ମାତ୍ର ବଫର।

- `as_init`: initialized prefix।
- `buf_ptr` / `buf_len` / `is_empty`: prefix ର ଠାବ, ଦୈର୍ଘ୍ୟ ଓ ଶୂନ୍ୟ ଯାଞ୍ଚ।
- `into_raw`: ମାଲିକୀୟ ତୋକେନ୍, ଠାବ ଓ ଦୈର୍ଘ୍ୟରେ ଭାଗ କରେ।
- `from_raw`: ତୋକେନ୍ ଠାରୁ ବଫର ପୁନଃସ୍ଥାପନ, ଲେଖିବା-ପଢ଼ିବା ଦୁଇଟି ବିଭାଜନ-ପଥର ତୋକେନ୍ ଗ୍ରହଣ କରେ।

`IoBufMut` ଲେଖିବା-ସାଧ୍ୟ ବଫର, `IoBuf` ଓ `SetLen` ବାର୍ଦ୍ଧକ୍ୟ କରେ।

- `as_uninit`: ସମ୍ପୂର୍ଣ୍ଣ capacity ର uninitialized view।
- `buf_mut_ptr` / `buf_cap`: ଲେଖିବା-ସାଧ୍ୟ ଠାବ ଓ ମୋଟ capacity।
- `into_raw_mut`: ତୋକେନ୍, ଲେଖିବା-ସାଧ୍ୟ ଠାବ ଓ ସମ୍ପୂର୍ଣ୍ଣ capacity ରେ ଭାଗ କରେ।

`SetLen` ଦୃଶ୍ୟମାନ initialized ଦୈର୍ଘ୍ୟ ସ୍ଥିର କରେ।

- `set_len`: ନୂତନ ଦୈର୍ଘ୍ୟ capacity ଚାକଚୋଡ଼ିବେକ ନାହିଁ, ତା' ତଳର ବାଇଟ୍ initialized ହେବା ଆବଶ୍ୟକ; ଅବଶିଷ୍ଟ capacity ନଥିବା ବଫର ସମ୍ପୂର୍ଣ୍ଣ ଦୃଶ୍ୟମାନ ରହେ।

`IoBuf` `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` ଓ `&'static str` ରେ ଅବଲମ୍ବିତ; `IoBufMut` ଓ `SetLen` ମାତ୍ର ପ୍ରଥମ ତିନି ରେ।

### scatter-gather

`IoSliceRaw` ଓ `IoSliceMutRaw` ପ୍ରତିଯୁଗ୍ମ `iovec` ର `#[repr(C)]` ଟେବଲ୍ ଇଟେମ୍, ପ୍ରତ୍ୟେକ ଶୂନ୍ୟ ଇଟେମ୍ ଧ୍ୟାୟରାଜ `EMPTY` ପ୍ରଦାନ କରେ; `WSABUF` layout ଭିନ୍ନ, କ୍ରମ-ବାଇଟ୍ ରୂପାନ୍ତର ଆବଶ୍ୟକ।

`IoVecBuf` ପଢ଼ିବା-ମାତ୍ର ବଫର ଭେକ୍ଟର।

- `vec_len` / `total_len`: ଉପାଦାନ ସଂଖ୍ୟା ଓ initialized ଦୈର୍ଘ୍ୟର ଯୋଗଫଳ।
- `into_raw_vec`: `min(vec_len, dst_li.len())` ଟି ଇଟେମ୍ ଲେଖେ, ଲେଖା ସଂଖ୍ୟା ଫେରାଏ।
- `from_raw`: ତୋକେନ୍ ଠାରୁ କଣ୍ଟେନର୍ ପୁନଃସ୍ଥାପନ।

`IoVecBufMut` ଲେଖିବା-ସାଧ୍ୟ ବଫର ଭେକ୍ଟର।

- `vec_len` / `total_cap`: ଉପାଦାନ ସଂଖ୍ୟା ଓ capacity ର ଯୋଗଫଳ।
- `into_raw_mut_vec`: `min(vec_len, dst_li.len())` ଟି ଲେଖିବା-ସାଧ୍ୟ ଇଟେମ୍ ଲେଖେ।
- `from_raw`: ତୋକେନ୍ ଠାରୁ କଣ୍ଟେନର୍ ପୁନଃସ୍ଥାପନ।
- `set_vec_len`: କ୍ରମାନୁସାରେ ମୋଟ ଦୈର୍ଘ୍ୟ ବାଟ ଅଲୋକ, ପରବର୍ତ୍ତୀ ଉପାଦାନ ଶୂନ୍ୟ କରେ।

`[B; N]` ତୋକେନ୍ କୁ stack ରେ ରଖେ; `Vec<B>` ଓ `Box<[B]>` ତୋକେନ୍ ଓ ଉପାଦାନ ସମାନ layout ହେଲେ in-place ହସ୍ତାନ୍ତର, ଭିନ୍ନ layout ହେଲେ ଅଲଗା ତୋକେନ୍ ଟେବଲ୍ ସୃଷ୍ଟି କରେ।

### ଡାଟା ବ୍ୟାଚ୍ ପ୍ରକ୍ରିୟାକରଣ

`UdpBatch` ଗୋଟିଏ କଲ୍‌ରେ ପଠାଉଥିବା datagram ବ୍ୟାଚ୍।

- `batch_len` / `batch_cap`: ବର୍ତ୍ତମାନ datagram ସଂଖ୍ୟା ଓ ସର୍ବୋଚ୍ଚ slot ସଂଖ୍ୟା।
- `into_raw_batch`: ଲୋଡ୍ ଇଟେମ୍ ଓ ଲକ୍ଷ୍ୟ ଠାବ ଉଭୟ ଲେଖେ, ଲେଖା ସଂଖ୍ୟା `batch_len`, ଲୋଡ୍ ଟେବଲ୍ ଓ ଠାବ ଟେବଲ୍ ତିନି ର ମଧ୍ୟମ ମୂଲ୍ୟ ନେଇଥାଏ।
- `from_raw_batch`: ତୋକେନ୍ ଠାରୁ ବ୍ୟାଚ୍ ପୁନଃସ୍ଥାପନ।

`UdpBatchMut` ଗୋଟିଏ କଲ୍‌ରେ ଗ୍ରହଣ କରୁଥିବା datagram ବ୍ୟାଚ୍।

- `batch_len` / `batch_cap`: slot ସଂଖ୍ୟା ଓ ସର୍ବୋଚ୍ଚ slot ସଂଖ୍ୟା।
- `into_raw_mut_batch`: ଲେଖିବା-ସାଧ୍ୟ ଲୋଡ୍ ଇଟେମ୍ ଲେଖେ।
- `from_raw_mut_batch`: ତୋକେନ୍ ଠାରୁ ବ୍ୟାଚ୍ ପୁନଃସ୍ଥାପନ।
- `set_batch_len`: କ୍ରମାନୁସାରେ metadata ପ୍ରୟୋଗ କରେ, ଅନିବୈକ୍ୟତ ଅନ୍ତରାତ୍ମକ slot ଶୂନ୍ୟ କରେ, `batch_len` ବଦଳାଏ ନାହିଁ।

`UdpPktMeta` ଏକ datagram ର ସମ୍ପୂର୍ଣ୍ଣ ମେଟାଡାଟା।

- `addr`: ଗ୍ରହଣ ସମୟରେ source ଠାବ ଅଥବା ପ୍ରସ୍ତାବନା ସମୟରେ destination ଠାବ।
- `len`: ଲୋଡ୍ ଦୈର୍ଘ୍ୟ।
- `gso_seg`: receive-side offload ରେ ବିତାଣ୍ଟିତ segment ବାଇଟ୍ ଆକାର, segment ସଂଖ୍ୟା ନୁହେଁ।
- `ecn`: datagram ର explicit congestion notification bit।

### ହାର୍ଡୱେର ଟୋପୋଲୋଜି ଓ core pinning

`Topology` process-ସମ୍ପୂର୍ଣ୍ଣ logic core ବର୍ଣ୍ଣନା କରେ, ଏବଂ placement ଧ୍ୟାୟରାଜ ଅନୁସାରେ pin ଲକ୍ଷ୍ୟ ବାଛେ।

- `probe`: ସ୍ଥାନୀୟ topology probe କରେ।
- `allowed_cpu_li`: process ଚାଲିପାରିବ ଥିବା core ସାଧାରଣକରଣ, container `cpuset` ଓ `taskset` ସୀମା ପୂର୍ବରୁ ପ୍ରତିଫଳିତ।
- `select_core_li`: `Placement` ଅନୁସାରେ ସର୍ବାଧିକ `cnt` ଟି core ବାଛିଥାଏ; `cnt` 0 ଅଥବା available ସେଟ୍ ଶୂନ୍ୟ ହେଲେ ଶୂନ୍ୟ ଟେବଲ୍ ଫେରାଏ।
- `pin_current` / `pin_verify`: ବର୍ତ୍ତମାନ thread କୁ ନିର୍ଦ୍ଦିଷ୍ଟ core ରେ pin କରେ, ଏବଂ ପଢ଼ି ସୁରକ୍ଷିତ କରେ।

`Placement` default `PerfCoreFirst`: ପ୍ରଥମେ ସମସ୍ତ performance core ର ପ୍ରଧାନ thread ନେଇଥାଏ, ତା'ପରେ efficiency core ର ପ୍ରଧାନ thread, ସର୍ବେଶ ଉଭା ପ୍ରକାର core ର SMT brother ପୂରଣ; `Auto` ପ୍ରଥମେ physical core ଭରିଥାଏ ତା'ପରେ brother core, big.LITTLE ବିଭାଗ ନାହିଁ; `PinList` ଡକରମାକର୍ତ୍ତା କ୍ରମ ରଖେ, available ସେଟ୍ ବାହାରର identity ଛାଡ଼େ, ପୁନଃପୁନଃ identity ମାତ୍ର ପ୍ରଥମ ଆସୁ ଛାଡ଼େ।

`CpuInfo` `id`, `kind` (`Perf` / `Eff`), `numa` ଓ `smt_group` ରେଖେ; ସମାନ physical core ର thread `smt_group` ସାଧାରଣ କରେ।`CoreId` ଓ `NumaId` ପ୍ରତିଯୁଗ୍ମ identity type।

### କ୍ରସ୍-କୋର୍ ଅବକେକ୍ ଓ drop ticket

ପ୍ରତ୍ୟେକ core ନିଜର `!Send` task ଅବସ୍ଥା ସ୍ୱତନ୍ତ୍ର ଧାରଣ କରେ, ଅନ୍ୟ core ଓ ବାହ୍ୟ thread ତାହା ମୁକ୍ତ କରିପାରିବେ ନାହିଁ।`DropTicket` ମାତ୍ର pointer ଓ ତା'ର ମୁକ୍ତ-କରିବେକ ଫଳ୍ଲୁସନ୍ ପ୍ରତିଷ୍ଠା-କୋର୍କୁ ଫେରାଏ, ତା' core thread ପ୍ରସ୍ତାବନା କରେ।

- `RemoteWake`: `wake` ଲକ୍ଷ୍ୟ core ର event loop interrupt କରେ; `wake_from_core` default `wake` କୁ forward କରେ, backend ସିଧା-send ପଥରେ specialize କରିପାରେ।
- `DropReturn::send_ticket`: producer ticket କୁ ଲକ୍ଷ୍ୟ core କୁ ବସାଇଥାଏ; ବିଫଳ ହେଲେ ticket ଫେରାଏ, ପୁନଃପ୍ରାୟାମ୍ ଅଥବା owner core ପହଞ୍ଚିଲାବେଳେ ମୁକ୍ତ-କରିବେକ ସମ୍ଭବ।
- `WakeSink`: ଲକ୍ଷ୍ୟ core ପାର୍ଶ୍ୱର ticket queue, `drop_return` producer handle ନେଇଥାଏ, `drain_ticket_li` ପ୍ରତ୍ୟେକ ticket ସମ୍ପାଦନା କରେ ଏବଂ ସଂଖ୍ୟା ଫେରାଏ, `has_pending` ମୁଖ୍ୟ loop ପାଇଁ ଆବଶ୍ୟକ ଯାଞ୍ଚ; closure ticket ସମ୍ପାଦନା ଅଥବା ଧାରଣ କରିବା ଆବଶ୍ୟକ, ଛାଡ଼ିଲେ ତା' ରକ୍ଷା ସଂରକ୍ଷଣ leak।
- `DropTicket`: ଅସୁରକ୍ଷିତ `new` pointer ଓ ମୁକ୍ତ-କରିବେକ ଫଳ୍ଲୁସନ୍ ସାହାଯ୍ୟରେ, `exec_on_owner` owner core ରେ ସମ୍ପାଦନା; `Copy` କିମ୍ବା `Drop` ନୁହେଁ, ଏକ ticket ଦୁଇବାର ସମ୍ପାଦନା ସମ୍ଭବ ନୁହେଁ, ଛାଡ଼ିଲେ ସ୍ପଷ୍ଟ leak, ଭୁଲ thread ରେ ନିମ୍ନସ୍ୱରରେ ମୁକ୍ତ ନୁହେଁ।

### ପ୍ଲାଟଫର୍ମ ଓ public network

`Platform` ଗୋଟିଏ backend ବାଛେ, `Topo`, `Wake` ଓ `Driver` ସମ୍ପୂର୍ଣ୍ଣ କରେ।

- `probe_topo`: hardware topology probe କରେ।
- `new_driver`: `DriverCfg` ଅନୁସାରେ event loop driver ଓ wakeup handle ସୃଷ୍ଟି, driver `Rc` ରେ ଫେରାଏ ଏବଂ ତା' ଉତ୍ପାଦନ thread ରେ ରହେ।

`IoDriver` ସ୍ୱତନ୍ତ୍ର core thread ଦ୍ୱାରା ଚାଳିତ।

- `flush_submit`: ଧନୁଡ଼ାରେ ଥିବା operation ସମ୍ପାଦନା, kernel କୁ ଦିଆଯାଇଥିବା ସଂଖ୍ୟା ଫେରାଏ; ପ୍ରତି-ଧନୁଡ଼ା କେତେ ସମ୍ପାଦନା `submit_all` ନିର୍ଣ୍ଣୟ କରେ।
- `submit_wait`: ପ୍ରଥମେ ସମ୍ପାଦନା ତା'ପରେ ସମ୍ପୂର୍ଣ୍ଣତା ଅପେକ୍ଷା, `None` ସମ୍ପୂର୍ଣ୍ଣତା, ଅବକେକ୍ ଅଥବା signal ପର୍ଯ୍ୟନ୍ତ ଅପେକ୍ଷା, `Some` ଅପେକ୍ଷା-ସମୟ ସୀମିତ।
- `reclaim_idle`: idle reclaim hook, ପ୍ରତି-ସେକେଣ୍ଡ ଆନୁମାନିକ ଥରେ, default ଶୂନ୍ଯ ଅବଲମ୍ବନ।
- `local_wake`: ଏହି loop ର wakeup handle ନେଇଥାଏ।

`DriverCfg` ring capacity ବର୍ଣ୍ଣନା କରେ, ସମସ୍ତ backend ପାଇଁ ସାଧାରଣ।

- default `sq_cap` 256, `cq_mult` 2, `fixed_fd_cap` 0, `submit_all` `true`।
- `cq_mult` completion queue ର submission queue ପାଇଁ ଗୁଣାଂକ, 1 ରୁ ବଡ଼ ହେଲେ loop ଅତ୍ୟଧିକ ସମୟରେ ଆସୁଥିବା completion ସୋର୍ପନ କରିପାରେ।
- `fixed_fd_cap` 0 ହେଲେ descriptor fixed registration band କରେ, backend per-operation descriptor submission କୁ ଫେରିଥାଏ।
- `submit_all` ସତ୍ୟ ହେଲେ ପ୍ରତି-ଧନୁଡ଼ା ସମସ୍ତ ଧନୁଡ଼ିତ operation ସମ୍ପାଦନା, ନଥିଲେ ବ୍ୟାଚ୍-ବ୍ୟାଚ୍ ସମ୍ପାଦନା।

`NetDriver` `IoDriver` ର ଉପରେ handle ଓ buffer pool ନିୟମାବଳୀ ମାତ୍ର ସ୍ଥିର କରେ।

- ସମ୍ପୂର୍ଣ୍ଣ type: thread-ସାଧ୍ୟ `UnboundSock`, driver-ଧାରିତ `Sock` ଓ `BufPool`, pool ରୁ ନିଆଯାଇଥିବା `ManagedBuf`।
- `sock_open` / `sock_adopt`: ପ୍ରଥମ driver-ସମ୍ପୂର୍ଣ୍ଣ thread ରେ unregistered handle ଖୋଲି କଂଫିଗୁର, ଫେରିଥିବା `UnboundSock` thread-ସାଧ୍ୟ; ଦ୍ୱିତୀୟ ଲକ୍ଷ୍ୟ core thread ରେ ଗ୍ରହଣ, ପ୍ରତ୍ୟେକ handle ମାତ୍ର ଥରେ ଗ୍ରହଣ।
- `sock_from_std_tcp` / `sock_from_std_udp`: ପୂର୍ବ-କଣେକ୍ଟିଡ୍ ଅଥବା ବାନ୍ଡିଂ ସ୍ଟାଣ୍ଡାର୍ଡ ଲାଇବ୍ରେରୀ handle ଗ୍ରହଣ, descriptor ପୁନଃ-ଖୋଲନାହିଁ।
- `buf_pool_new`: `buf_cap` ଟି `buf_len` ବାଇଟ୍ buffer pool ସୃଷ୍ଟି।
- `sock_close`: handle ବନ୍ଦ, kernel descriptor ମୁକ୍ତ ପରେ ସମ୍ପୂର୍ଣ୍ଣ।
- `sock_drop`: ସମକାଳୀନ ବିନଷ୍ଟି ଚୁକ୍ତି, ଅନୁମୋଦିତ ଭାବରେ ହ୍ୟାଣ୍ଡଲ୍ ସିଧାସଳଖ ଫିଙ୍ଗି ଦିଆଯାଏ। ଉପର ସ୍ତରର ବିନଷ୍ଟି ଏହାଦ୍ୱାରା ଆମନ୍ତ୍ରିତ ଥ୍ରେଡ୍‌ରେ ଶୂନ୍ୟ ଅଲୋକେସନରେ ମୁକ୍ତ ହୁଏ; କୌଣସି ଟାସ୍କ କୁଇ ନ କରେ, ଏବଂ ଏଭେଣ୍ଟ ଲୁପ୍ ଚାଲୁଥିବା ପ୍ରତିଷ୍ଠା କରେ ନାହିଁ; ବ୍ୟାକ୍‌엔୍ଡ୍ ଅଭିଲେଖନ କରି ପଞ୍ଜୀ କିମ୍ବା ପ୍ରସ୍ତୁତ ସ୍ଲଟ୍‌କୁ ତୁରନ୍ତ ଫିରାଇ ଦେଇପାରେ।

`Domain` `V4` / `V6`, `from_addr` address ଠାରୁ family ନିଅରେ।`SockType` `Stream` / `Dgram`।`SockCfg` ଖୋଲିବା-ସମୟ option ବର୍ଣ୍ଣନା: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` ଓ `v6_only`, default ସମସ୍ତ band ଅଥବା `None`, ସିଷ୍ଟମ୍ ନିର୍ଣ୍ଣୟ।

### ପରସ୍ପର-ଭିନ୍ନ protocol ଓ file driver

`TcpDriver` `NetDriver` ର ଉପରେ byte-stream operation ପ୍ରଦାନ।

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`।
- `tcp_accept_unbound`: unregistered handle ଓ peer address ଫେରାଏ, handle ପରେ `sock_adopt` ଦ୍ୱାରା ଗ୍ରହଣ।
- `tcp_connect` / `tcp_connect_with`: ଦ୍ୱିତୀୟକ handshake ଭିତରେ ପ୍ରଥମ payload ଅଧାନ୍ତରିତ କରିପାରେ, ଅସମର୍ଥ backend connection ସମ୍ପୂର୍ଣ୍ଣ ପରେ ପଠାଏ।
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: ସର୍ବେଶ ପ୍ରଥମେ pool ରୁ `ManagedBuf` ଫେରାଏ, ବାଇଟ୍ ସଂଖ୍ୟା ଫେରାଏ ନାହିଁ।
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: zero-copy ଅସମ୍ଭବ ହେଲେ ସାଧାରଣ send କୁ ଫେରାଏ, kernel କୁ ଦିଆଯାଇଥିବା ବାଇଟ୍ ସଂଖ୍ୟା ଫେରାଏ, ଅନନକିତ ଅବସ୍ଥା ପ୍ରତିଶୃତି ନାହିଁ।
- `tcp_shutdown`: `Shutdown` ଅନୁସାରେ half-close ଅଥବା full close।

`AsDriverSock<D>` socket wrapper ରୁ driver ଓ handle ପ୍ରଦାନ: `driver` `&Rc<D>` ଫେରାଏ, `driver_sock` `&D::Sock` ଫେରାଏ।

`KtlsKey` kernel TLS offload ର key material ସଂରକ୍ଷଣ: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` ଓ `seq`; `key_slice` / `iv_slice` ମାତ୍ର valid ବାଇଟ୍ ଫେରାଏ; `Debug` key ଲୁଚାଏ; drop volatile write ଦ୍ୱାରା ଶୂନ୍ୟ କରେ।`KtlsVersion` `Tls12` / `Tls13`, `KtlsCipher` `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`।

`AsKtlsFd` optional offload ପ୍ରଦାନ: default `ktls_raw_fd` `None` ଫେରାଏ, `install_ktls` ଅସମର୍ଥ ଫେରାଏ, `&T` ଓ `&mut T` auto forward।

`UdpDriver` async ଓ non-blocking ଦୁଇଟି ପଥ ସମାନବେଳେ ପ୍ରଦାନ।

- `udp_bind` / `udp_connect` / `udp_local_addr`; କଣେକ୍ଟିଂ ପରେ ଅଧିକ ଶହୀ connected datagram କଲ୍ ବ୍ୟବହାର ସମ୍ଭବ।
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend ଗ୍ରହଣ ପରେ ଅଣଦୃଷ୍ଟ; `gso_max_seg` ପ୍ରତି-segment payload ବାଇଟ୍ ସଂଖ୍ୟା, 1 ଅର୍ଥ ଅସମ୍ଭବ।
- `udp_recv_from` / `udp_send_to`: ଏକ datagram।
- `udp_recv_batch` / `udp_send_batch`: datagram ସଂଖ୍ୟା ଫେରାଏ, ବାଇଟ୍ ସଂଖ୍ୟା ନୁହେଁ।
- `udp_send_gso`: `seg_size` ଅନୁସାରେ ଧାଡ଼ି-segment ରେ କାଟେ, ମୋଟ payload ବାଇଟ୍ ସଂଖ୍ୟା ଫେରାଏ, segment ସଂଖ୍ୟା ନୁହେଁ।
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: ମାତ୍ର ଥରେ ପ୍ରୟାମ୍, କେବଳ `WouldBlock` ଅଥବା `EAGAIN` `None` ଫେରାଏ।

`UdsDriver` path ଦ୍ୱାରା local stream ସମାନକରଣ।

- `uds_bind`: listen handle ସୃଷ୍ଟି ଓ bind, driver ସିଧା ଧାରଣ।
- `uds_listen` / `uds_accept_unbound` / `uds_connect`।
- `uds_recv` / `uds_send` / `uds_shutdown`।
- `UdsHandlePassDriver`: ଆଟୋମିକ୍ ଭାବରେ ମେସେଜ୍ ସହିତ ନେଟିଭ୍ ହ୍ୟାଣ୍ଡଲ୍ ତାଲିକାକୁ ପଠାଇ ଏବଂ ପ୍ରାପ୍ତ କରିଥାଏ।

`WatchDriver` ଏବଂ `MountWatchDriver` ସିଷ୍ଟମ୍ ନିରୀକ୍ଷଣ ଏବଂ ଭଲ୍ୟୁମ୍ ମାଉଣ୍ଟ ପରିବର୍ତ୍ତନକୁ ଏକାହିଁ ଇଭେଣ୍ଟ ଲୁପ୍‌ରେ ସମ୍ପଲେଷିତ କରେ।

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` ଏବଂ `raw_fd_wait`।
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` ଏବଂ `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`)।

`ProcSpawnDriver` ଏବଂ `TtyDriver` କ୍ରସ୍-ପ୍ଲାଟଫର୍ମ ପ୍ରକ୍ରିୟା ଜନ୍ମା ଏବଂ ଟର୍ମିନାଲ୍ ମୋଡ୍ ଚୁକ୍ତି ପ୍ରଦାନ କରେ, ଯେଉଁଥିରେ `ProcSignal` `Interrupt`, `Terminate`, `Kill`, `Suspend` ଏବଂ `Resume`କୁ ଅନ୍ତର୍ଭୁକ୍ତ କରେ।

`FsDriver` `IoDriver` ର ଉପରେ file ଓ directory operation ପ୍ରଦାନ।

- `direct_supported`: default `false`; ସତ୍ୟ ହେଲେ ଡକରମାକର୍ତ୍ତା `OpenOpt::direct` ପ୍ରୟାମ୍ କରିପାରେ।
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`।
- `file_close`: handle ସମ୍ଭବ, ବନ୍ଦ ପରେ ବ୍ୟବହାର compilation error।
- `file_drop`: ସମକାଳୀନ ବିନଷ୍ଟି ଚୁକ୍ତି, ଅନୁମୋଦିତ ଭାବରେ ହ୍ୟାଣ୍ଡଲ୍ ସିଧାସଳଖ ଫିଙ୍ଗି ଦିଆଯାଏ। `File` ବିନଷ୍ଟି ସମୟରେ ଏହାଦ୍ୱାରା ଆମନ୍ତ୍ରିତ ଥ୍ରେଡ୍‌ରେ ଶୂନ୍ୟ ଅଲୋକେସନରେ ମୁକ୍ତ ହୁଏ, `file_close` ସହ ଦ୍ୱି-ରେଳ ଗଠନ କରେ; ବ୍ୟାକ୍‌엔୍ଡ୍ ଅଭିଲେଖନ କରି ବର୍ଣ୍ଣନାତ୍ମକ ଓ ଲକ୍ ଅବସ୍ଥାକୁ ସମକାଳୀନ ଭାବରେ ଫିରାଇ ଦେଇପାରେ।
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`।

`OpenOpt` ଖୋଲିବା option ବର୍ଣ୍ଣନା: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` ଓ `mode`, default କୌଣସି permission ଅନୁରୋଧ ନାହିଁ, `mode` default `0o666`।backend `direct` ପୂରଣ କରିପାରିଲେ open ବିଫଳ, ନିମ୍ନସ୍ୱର buffer ହୁଏ ନାହିଁ; `no_cache` ଅଣଦୃଷ୍ଟ ସମ୍ଭବ।

`SyncMode` `Data`, `Barrier` ଓ `Full`, ସର୍ବେଶ ସର୍ବୋଚ୍ଚ, device ଅଧିକ ଦୁର୍ବଳ ହେଲେ ସମ୍ଭବ ସର୍ବୋଚ୍ଚ flush ସମ୍ପାଦନା ସଫଳତା ରିପୋର୍ଟ।`Advise` `DontNeed`, `Sequential` ଓ `Random`।

`FileStat` `size`, `is_file`, `is_dir` ଓ `mtime_ns` ରଖେ, modification time signed nanosecond, epoch ପୂର୍ବରୁ ସମ୍ଭବ।`DirEntry` `name`, `is_file` ଓ `is_dir` ରଖେ, `name_str` name UTF-8 ନୁହେଁ ହେଲେ `None` ଫେରାଏ।

`AsDriverFile<D>` `driver` ଓ `driver_file` ପ୍ରଦାନ।`SendFileDriver` ସମାନବେଳେ `TcpDriver` ଓ `FsDriver` ଆବଶ୍ୟକ, `send_file_raw` file range କୁ stream handle କୁ ପଠାଏ, ପରିବହନ ବାଇଟ୍ ସଂଖ୍ୟା ଫେରାଏ।

### stream trait ଓ scheduling hook

stream trait କେବଳ ownership loan, ଫେରିଥିବା future ସମସ୍ତ `Send` constraint ବିହୀନ, `use<..>` exact borrow capture, ତେଣୁ wrapper type `.await` ପାର୍ଶ୍ୱରେ `&mut` ଧାରଣ ସମ୍ଭବ।

`AsyncReadRent` ଧାଡ଼ି-ପଢ଼ିବା ନିଜ-ମାଲିକୀୟ ବଫରରେ।

- `read`: ସଫଳ ହେଲେ `Ok(n)` `0..=buf_cap()` ମଧ୍ୟରେ, ବଫର ଏହି `n` ବାଇଟ୍ initialized prefix ରେ; `Ok(0)` input ସମ୍ପୂର୍ଣ୍ଣ ଅଥବା capacity ଅନୁପସ୍ଥିତ ଅର୍ଥ।
- `read_vec`: ଉପାଦାନ-ଧାଡ଼ି ଧାଡ଼ି-ଲେଖନ, ଯୋଜିତ ବଫରରେ ଥରେ `read` ସମାନ।
- `&mut T` auto forward।

`AsyncWriteRent` ନିଜ-ମାଲିକୀୟ ବଫରରୁ ଧାଡ଼ି-ଲେଖିବା।

- `write`: ଗୋଟିଏ କଲ୍‌ରେ ସର୍ବାଧିକ ଥରେ submit, short count ସାଧାରଣ; `Ok(0)` ବଫର ଶୂନ୍ୟ ଅଥବା receiver ଅଧିକ ଗ୍ରହଣ ନକରିବେକ।
- `write_vec`, `flush`, `shutdown`।
- `&mut T` auto forward।

`AsyncReadAtRent` `&self` ଦ୍ୱାରା offset ରେ ପଢ଼େ, file cursor ପ୍ରଗତି ନାହିଁ; `&T` ଓ `&mut T` ଉଭୟ forward।

`AsyncWriteAtRent` `&mut self` ଦ୍ୱାରା offset ରେ ଲେଖେ, exclusive ପରିବର୍ତ୍ତା interleave ଆରକ୍ଷଣ; `&mut T` forward।

`AsyncReadManaged` read-only window loan, ଧାଡ଼ି-ବାଇଟ୍ copy ଆରକ୍ଷଣ।

- `fill_buf`: ତୁର୍ଣ୍ଣବେଳେ ପଢ଼ାଯିବା-ସାଧ୍ୟ window ଫେରାଏ, ଶୂନ୍ଯ window input ସମ୍ପୂର୍ଣ୍ଣ ଅର୍ଥ, borrow ସମୟରେ stream ଅଧିକ ଗତିପାରିବ ନାହିଁ।
- `consume`: ପୂର୍ବ window ମୁଣ୍ଡରୁ `amt` ବାଇଟ୍ retire; ଏହି window ଦୈର୍ଘ୍ୟ ଚାକଚୋଡ଼ିବେକ, ଅବଲମ୍ବନକର୍ତ୍ତା truncate ଅଥବା panic କରିପାରେ।
- `&mut T` auto forward।

`LocalSpawn` owner core ରେ boxed task queue, task `Send` ବିହୀନ, `Rc` ଓ `RefCell` ଯେପରି single-thread state capture; `&T` ଓ `Rc<T>` forward।

`Clock` owner core ରୁ monotonic nanosecond ପଢ଼େ, origin ଅଲଗା, କେବଳ ସମାନ clock ର ପାଠ ସହ ତୁଳନା; `&T` ଓ `Rc<T>` forward।

`ReclaimHook` loop ର low-frequency idle reclaim subscribe, `on_reclaim` `now_ns` ଗ୍ରହଣ କରି hook କେତେ state ମୁକ୍ତ କରିବେକ ନିର୍ଣ୍ଣୟ; method `&self` ଗ୍ରହଣ, `Rc<dyn ReclaimHook>` ରେ ସିଧା register; `&T` ଓ `Rc<T>` forward।

### ତ୍ରୁଟି ଓ outcome

`BufResult<T, B>` `(io::Result<T>, B)`, ବିଫଳ ହେଲେ ବି ବଫର ସହ-ମୁକ୍ତ, ସିଧା `let (res, buf)` destructure।

`TraitError` `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` ଓ `InvalidArg` ଆବୃତ୍ତି, `io::Error` କୁ ରୂପାନ୍ତର ସମ୍ଭବ: `Io` ସିଧା pass-through, ଅନ୍ୟ variant `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` ଓ `InvalidInput` କୁ ମାପିଥାଏ।

`assert_size!` compile-time ରେ byte size ନିର୍ଦ୍ଧାରଣ: `assert_size!(T, 64)` exact 64, `assert_size!(T <= 24)` 24 ଚାକଚୋଡ଼ିବା band।

`assert_align!` compile-time ରେ align ନି
