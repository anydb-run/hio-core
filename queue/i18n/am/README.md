# hio_queue

የhio ግባዝ ወቅት lock-free ክዋሪንዎችና በፕሮሰሶች መካከል የተካፈለ ማስታወሻ ክፍል። የተወሰነ ውድቀት፣ capacity-1 ምስጋገር፣ ያልተወሰነ ቅጽል-ክዋሪን፣ እና በተካፈለ ማስታወሻ ማፍሰሻ ላይ ያሉ ውድቀቶችና ገጽ-slab ይሰጣል። የመንቃት ወገን ሶስት-ሁኔታ ምልክት፣ ቶፖሎጂ-ግንዛቤ backoff፣ በፕሮሰስ ውስጥ አድራሻ ግባበት፣ እና በፕሮሰሶች መካከል futex እና wait-on-address ንብርብሮች ይሰጣል።

ክዋሪንዎቹ በራሳቸው atomic operation ብቻ ይጠቀማሉ፤ መተፍጠራትና መንቃት በፕላትፎም system call ይሄዳሉ፣ አድራሻ ግባበት ንጽጽራት ያላሉ ሲስተሞች ላይ በፕሮሰስ ውስጥ የሁኔታ ተለዋዋጭ bucket table ላይ ይመለሳሉ። በፕሮሰስ ውስጥ ያሉ ውድቀቶች፣ single-slot እና ቅጽል-ክዋሪኖች ሁሉ በ `RawQueue` መተግበሪያ ስር ይሳብሳባሉ፤ selector እና ግባበት ሎጂክ ልዩ ክዋሪን ዓይነት ማለት አያስፈልጋቸውም።

## የአፈጣጠር መፈተን

${ ./bench.md }

## ዋና ዋና ባህሪያት

- የcache line ማጣሪያ፡ `CachePad` በግብ ለሆነ architecture የcache line ስምጥረት (x86_64፣ aarch64፣ arm64ec፣ powerpc64 = 128 bytes) ይስማማል፤ producer እና consumer cursor በልዩ rows ላይ ስለሆኑ false sharing ይከለከላል።
- የተወሰነ ውድቀት፡ የ `SpscRing`፣ `MpscRing`፣ `MpmcRing` slot arrays በlogical capacity ትከላይ ናቸው፤ ticket numbers በእያንዳንዱ loop ያልተጠቀሙ tail positionsን ያሳጥማሉ፤ producers በfast path ላይ consumer cursor አያነቁም። `SpscRing` እና `LazySpscRing` batch push እና pop ይቆጥራሉ፣ `MpscRing` batch pop ይቆጥራል፤ `LazySpscRing` ከመጀመሪያው ጻፊያ በፊት slot memory አያዘጋጅም።
- Single-slot ምስጋገር፡ `OneSpsc` single slot እና atomic state word ይጠቀማል፣ `OneMpsc`፣ `OneMpmc` double slot እና ticket numbers ይጠቀማሉ፤ logical capacity 1 ላይ ቀሪ ነው፤ storage inline ነው፣ heap memory አያዘጋጅም።
- ቅጽል-ክዋሪን፡ የ `SpscSeg`፣ `MpscSeg`፣ `MpmcSeg` capacity ወሳክ የለውም፤ messages በblocks ይዋኑ፣ የተጨረሱ blocks ግባ-መከማቻ pool ውስጥ ይገባሉ፣ በረጅም ጊዜ ሁኔታ አልlocator በቀጣይነት አይተጠቃም።

  በblock ውስጥ እያንዳንዱ slot `WRITE`፣ `READ`፣ `DESTROY` ሁኔታ አለው፤ ከመጨረሻው ያነቃው ሙሉ blockን ይመልሰዋል።

  Producers CAS ጋር ticket numbersን ይቀበላሉ፤ በblock ውስጥ ከመጨረሻው accessible slot ባገኘው producer ከvalue ጻፊያ በፊት successor block ያዘጋጃል፣ ስለዚህ consumers successor block ፈልገው ይዘሩ block አይሸፍቱም።

  የ `MpscSeg` consumers published slots ብቻ ያነቃሉ፤ የ `MpmcSeg` consumers ጠንቀካማ ticket number ባገኙ ከጊዜ ተገልጋዩ producer value እስከጻፈ ይጠብቃሉ።

  ያልተወሰነ MPMC በproducer thread ላይ ቅጽል-ክዋሪን `MpmcShardSeg` አለው፡ እያንዳንዱ lane ገለልተኛ ቅጽል-ክዋሪን ነው፣ እያንዳንዱ ሙሉ reclamation protocolን ይጠብቃል፤ producers እና consumers ካፈቀሱት ticket line ላይ አይፋራሉ፣ consumers በ `used` bitmap በተጠቀሙ lanes ብቻ ይቆጥራሉ።

  Lanes በፍላጎት ይዘጋጃሉ፣ እያንዳንዱ ጥንካሬ spare blocks ብቻ ይቀምጣል፤ ያልተጠቀሙ lanes message blocks አያዘጋጁም።
- የመንቃት ምልክት፡ `AwakeFlag` `IDLE`፣ `NOTIFIED`፣ `AWAKE` ሶስት ሁኔታዎችን ያስገድዳል፤ `mark_notified` ግቡ ከነቀ ከሆነ ወዲያ ይመልሳል፣ የሌላኛው wake-up ጉዞ ውስጥ ከቆየ claim መፈጸም ይጠብቃል፣ መወርወር ከሆነ ዳግም claim ተደርጎ system call ይጀምራል፤ `reset_to_idle` ከመተፍጠር ጋር ያለው wake-up ይመልሳል፣ wake-up መጥፋት ይከለከላል።
- የተወሃሃደ መተፍጠር gate፡ `SleepGate` gate state፣ cache line padding እና `light_barrier` / `heavy_barrier` pairsን በአንድ ቦታ ይሰብስባል፣ ለselector፣ runtime core እና UI loop በአጠቃላይ ይጠቀማል። ሁኔታዎች `IDLE`፣ `ARMED`፣ `PENDING`፣ `SIGNALED` ናቸው፡ ከclaim በኋላ በመጀመሪያ በ `PENDING` ይቆማል፣ wake-up ሲሳክ ብቻ `SIGNALED` ይጠብቃል፣ ሲቀረም ወደ `ARMED` ይመለሳል፣ ስለዚህ in-flight claim የማየቱ ወገን ማገጃ ይጠብቃል፣ ከመግባት ወጣ wake-upን notified ብሎ አይቆጥርም። `AwakeFlag` wake-up ሲቀረም `NOTIFIED` bitን ይወሰዳል፣ retry በራሱ ቀዳሚ mark ላይ አይቆጠብም።
- አንድ-ጊዜ ምስጋገር፡ `oneshot` በአንድ `fetch_or` value እና wake-up ይለያል፣ receiver በአንድ reading ይወስዳል፤ async waker inline ይቆጥራል፣ በቀጣይነት polling ከመቻጠፍ ነው፣ async polling፣ non-blocking receive፣ receiver cancellation እና drop-ገብተኛ shutdown ይቆጥራል።
- Backoff እና መተፍጠር፡ `Backoff` እና `BackoffCfg` spin፣ yield በሁለት ደረጃ budget ይግጅታሉ፣ default values በarchitecture እና በጥቅም ያለ CPU count ይመረጣሉ፣ `set_cfg` global configን መቀየር ይችላል። `park` module በፕሮሰስ ውስጥ `wait`፣ `wait_timeout`፣ `wake_one`፣ `wake_all`፣ እና ከasymmetric barriers ተጣጣፊ `Doorbell` ይሰጣል።
- Raw queue interface፡ `RawQueue` push፣ pop፣ length እና capacity queriesን በአንድነት ይሰጣል፤ `RawSelectQueue` `try_select` ጋር token ይውሰዳል፣ `read_token` ጋር elements ይንቀሳቀሳል፣ MPMC implementation በselect ስጺ slot ይወስዳል።
- የተካፈለ ማስታወሻ header ላይ layout fingerprint በlocal FNV-1a ይሰላል፣ shared rings እና slab hash library አይጠቀሙም፤ `ihash` Windows named semaphore wait table cache ብቻ ላይ ይጠቀማል።
- በፕሮሰሶች መካከል ግባበት፡ `OsSharedPark` [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) ላይ `SharedPark`ን ያዘጋጃል፣ macOS `os_sync_wait_on_address` ይጠቀማል፣ Linux `FUTEX_WAIT_BITSET` እና monotonic clock deadline ይጠቀማሉ። `ShmParkTable` እና `ShmParkCtx` wait count tableን በተካፈለ mapping ውስጥ ያስቀምጣሉ፣ በmapping base address ላይ offset ይሰላሉ።
- የተካፈለ ማስታወሻ rings እና slabs፡ `ShmSpscRing`፣ `ShmMpscRing` internal pointersን ከmapping base ጋር የተያያዙ byte offsets በመግለጽ ይቆጥራሉ፣ በተለያዩ ፕሮሰሶች ውስጥ በተለያዩ virtual addresses ላይ መጣመር ይችላሉ፤ `ShmPagedSlab` fixed pages፣ bitmaps እና generational seqlock ጋር snapshot reading ይሰጣል።

## የባህሪ መቆጣጠሪያ

- `default`፡ `std` እና `shm` በአንድ ጊዜ ይቀበላል።
- `std`፡ በመገለብያ `hio_trait/std`፣ `thiserror?/std`፣ `libc` እና (Windows target ብቻ) `ihash`ን ይቀበላል። በፕሮሰስ ውስጥ አድራሻ ግባበት እና doorbell (`park`፣ `Doorbell`፣ `OsSharedPark`)፣ `oneshot` አንድ-ጊዜ ምስጋገር፣ `ShmError` ከ `std::io::Error` ወደ conversion፣ እና በCPU count ላይ የተመሠረተ backoff config detection ይጨምራል፤ Windows named semaphore wait table `ihash` ይጠቀማል።
- `shm`፡ `thiserror` አስገባ። `ShmSpscRing`፣ `ShmMpscRing`፣ `ShmPagedSlab`፣ `ShmHandle`፣ `ShmSlabHdr` እና `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX` አዳዲስ ተጨመረ።
- `spin-stats`፡ በመሰረዝ `std` ይከፈታል። የስነ-ስጋት ጠቅላ መሸጋገር እና በማልሳት ንቁ የመነቃቂያ መቁጠሪያዎች (`spin_stat::Stats`፣ `take` እና `record_*`) ተጨምሯል፤ ለመለኪያ መሣሪያዎች ጉዞን ወደ ስነ-ስጋት ለማገናዘብ፤ የመምረጫ መቁጠሪያው `hio_chan::spin_stat` ውስጥ ተገልቧል። በነፃ ይዘጋል፣ ከተከፈተ በየደረጃ መሸጋገር ጥቂት ተጨማሪ የእዛዚ ይጨምራል።

`std` ሲዝገር (`--no-default-features`)፣ ሙሉው ጠቅል `#![no_std]` + `alloc` ጋር ይገነባል፡ የፕሮሰስ ውስጥ ድሮች፣ የአንድ-ሳጥን ድር፣ የተከፋፈለ ድር፣ `Backoff`፣ `AwakeFlag` እና `ShmParkTable`/`ShmParkCtx` ገና ይጠቀማሉ፣ የማስገባት ደረጃው ወደ `core::hint::spin_loop()` ይቀራሳል፣ ተሸጋጊዎች ንጹር የማሕደር `fence` ይከተላሉ፤ `park`፣ `Doorbell`፣ `OsSharedPark` እና `std::io::Error` ማደዯቅ ይወገዳሉ። `shm` ተጨማሪ ሲዝገር የጋራ መቆጣጠሪያ ድሮች፣ የጋራ መቆጣጠሪያ ስላብ፣ `ShmError` እና `thiserror` መገኛ ይወገዳሉ፣ በዚህ ጊዜ የመገኛ ግንባታው `std`፣ `libc` እና `windows-sys` አይጠቅልም።

## የፋይል አቀማመጥ

ውጭኛዎች በመንገድ የሚጠቀሱት ብቻ `pub mod` ይቆያሉ (`backoff`፣ `barrier`፣ `park`፣ `spin_stat`)፤ የቀሩት ሞዶዎች ግሎባል ናቸው፣ ህገጋዊ አባላት በክሬት ረገር ጥግ ሁኔታ ይወጣሉ።

- `src/lib.rs`፡ የሞዶ ማስታወቂያ፣ ባሕርያ ማስቆም እና ህገጋዊ ማውጫ።
- `src/raw.rs`፡ `RawQueue` እና `RawSelectQueue` ፍራይት።
- `src/pad.rs`፡ የካሽ-ሊን ምደባ መከተያ `CachePad`።
- `src/lap.rs`፡ ገደብ ያለው ድሮ የትኬት ስሌት እና የሳጥን ማገናዘብ።
- `src/heap.rs`፡ በግሊብስ በታች የሕክም መሰብሰብ ጥቅል መቀነስ፣ ከእያንዳንዱ ልቀት `malloc_trim` እንዳይነቀጥቅ።
- `src/shm_util.rs`፡ የጋራ ክፍል ምደባ፣ አቀማመጥ ስሌት እና የወሰን ማረጋገጫ ረዳት።
- `src/spsc_ring.rs`፡ ገደብ ያለው SPSC ድሮ እና ቆጣቢ ክፍፍል ቅጽ።
- `src/mpsc_ring.rs`፡ ገደብ ያለው MPSC ድሮ።
- `src/mpmc_ring.rs`፡ ገደብ ያለው MPMC ድሮ።
- `src/turn_ring.rs`፡ `MpscRing` እና `MpmcRing` የጋራ የትኬት ድሮ፣ ውስጣዊ ዓይነት፣ ወደ ውጭ አይወጣም።
- `src/seg_spare.rs`፡ የተከፋፈለ ድር የድጋፍ ሳጥን ጥቅል `SparePool` እና የሳጥን ፕሮቶኮል `SpareBlock`፣ ውስጣዊ ዓይነቶች።
- `src/one.rs`፡ አቅም 1 SPSC፣ MPSC፣ MPMC ድር።
- `src/seg_spsc.rs`፡ ያልተገደበ SPSC የተከፋፈለ ድር።
- `src/seg_mpsc.rs`፡ ያልተገደበ MPSC የተከፋፈለ ድር፣ ቅጠተኛ-ትኬት ሰንሰለት፣ በመጋጠሚያዎች መካከል አጠቃላይ FIFO።
- `src/seg_shard.rs`፡ MPSC እና MPMC የጎብናፍ ድር የጋራ የጎብናፍ ሜካኒዝ፡ የስነ-ስጋት ጎብናፍ ካሽ፣ ቆጣቢ ማስቀረን ሰዊት፣ የመጀመሪያ ስቀጥላ ስጋ፣ የድጋፍ ሳጥን መሰብሰብ፣ የቢት ናሙና መርመራ እና መፍጠር (`std` ባሕርያ)።
- `src/seg_mpsc_shard.rs`፡ ያልተገደበ MPSC የመጋጠሚያ-ስነ-ስጋት ጎብናፍ ቅጽ፣ በእያንዳንዱ ጎብናፍ ነጻ `MpscSeg`፣ በአንድ ስነ-ስጋት ውስጥ FIFO፣ በስነ-ስጋቶች መካከል ያልተስተዋረደ (`std` ባሕርያ)።
- `src/seg_mpmc.rs`፡ ያልተገደበ MPMC የተከፋፈለ ድር፣ ቅጠተኛ-ትኬት ሰንሰለት፣ በመጋጠሚያዎች መካከል አጠቃላይ FIFO።
- `src/seg_mpmc_shard.rs`፡ ያልተገደበ MPMC የመጋጠሚያ-ስነ-ስጋት ጎብናፍ ቅጽ፣ በእያንዳንዱ ጎብናፍ ነጻ `MpmcSeg`፣ ማጠቃቀሚያዎች ሁሉንም ጎብናፎች ይመርመራሉ፤ በአንድ ስነ-ስጋት ውስጥ FIFO፣ በስነ-ስጋቶች መካከል ያልተስተዋረደ (`std` ባሕርያ)።
- `src/awake.rs`፡ ሶስት-ሁኔታ የመቆጣጠር ምልክት።
- `src/sleep_gate.rs`፡ የማርከዝ ባንዝ `SleepGate`፣ በማልሳት መወከል ሁኔታ `PENDING` ጨምሮ።
- `src/oneshot.rs`፡ አንድ-ጊዜ አንድ-ግዴፈ ማስገባት `OneshotTx`፣ `OneshotRx` እና `oneshot` (`std` ባሕርያ)።
- `src/backoff.rs`፡ መሽከረከር እና ማስገባት መሸጋገር።
- `src/park.rs`፡ በፕሮሰስ ውስጥ የአድራሻ ጉዞ፣ መቆጣጠር እና ብጃቆ (`std` ባሕርያ)።
- `src/barrier.rs`፡ የመቆጣጠር ወሰን የማሕደር ተሸጋጊ፣ ራብዕ ግብቦች።
  - ያልተመጣጠነ ጥምረት፡ `light_barrier`፣ `heavy_barrier`፣ `light_barrier_free`። ሊኑክስ አስፈላጊ `membarrier` ሲወዝግ የሞቀ መንገድ ዜሮ የማሕደር ፈርስ ነው፣ ሊንዳውስ `compiler_fence` ጋር አብሮ ጠባብ መንገድ `FlushProcessWriteBuffers` ይገታል፤ `light_barrier_free` የጣቢያ ቀላል ገጽ ማሕደር-ፈርስ ከሆነ ይረዳል፣ ጠቃቹ ጥምረት በሁለቱ ፕሮቶኮሎች መካከል ለመምረጥ።
  - ተመጣጣኝ SC፡ `sc_fence`፣ `sc_edge`፣ `sc_fence_after_rmw`።
  - ከRMW በኋላ የመርመራ ረዳት፡ `light_probe_after_rmw_u8`፣ `sc_probe_after_rmw_u8`፣ `light_probe_u8`፣ `sc_probe_u8`።
  - የማቆያ ፈርስ፡ `park_fence`።
- `src/park_shared.rs`፡ በፕሮሰሶች መካከል `SharedPark` ደረክ (`std` ባሕርያ) እና `std` ሳይኖር የሚጠቀም የጋራ ጉዞ ሰዊት።
- `src/shm_ring.rs`፡ የጋራ መቆጣጠሪያ SPSC እና MPSC ድሮች (`shm` ባሕርያ)።
- `src/shm_slab.rs`፡ የጋራ መቆጣጠሪያ ገጽ-ክፍፍል ስላብ (`shm` ባሕርያ)።
- `src/spin_stat.rs`፡ የስነ-ስጋት ጠቅላ መሸጋገር እና በማልሳት ንቁ የመነቃቂያ መቁጠሪያዎች (`spin-stats` ባሕርያ)።
- `src/error.rs`፡ `ShmError` (`shm` ባሕርያ)።

## መጠቀም እና መዋቅር

በፕሮሰስ ውስጥ ያሉ ሉብ፣ ልጥፍ-አንድ እና ክፍል-ኪው ሁሉም `hio_queue::RawQueue` ያሟላሉ። ማስገባት እና መውሰድ ፍጫ ሜሎዶች ሁሉም `unsafe` ናቸው፦ ተደጋጋሚያን እያንዳንዱ ኪው ለቆጠመው አመሳሪ እና ጠቃሚ ቁጥር ብቻ እንዳለው ማረጋገጥ አለባቸው፤ SPSC አንድ አመሳሪ አንድ ጠቃሚ፣ MPSC ብዙ አመሳሪ አንድ ጠቃሚ፣ MPMC ማንኛውንም። `len`፣ `cap`፣ `is_empty` እና `is_full` ትንበያ-ብቻ አርጎች ሲሆኑ ጥንቃቄ ሳይፈልጉ ማካፈል ይቻላል። `MultiProducer` እና `MultiConsumer` መዘክሪ-ስልጠታዎች ብዙ አመሳሪዎችን ወይም ጠቃሚዎችን ይፈቅዳሉ፤ ከፍ-ደረጃ መተላለፊያዎች በዚህ መሠረት ፍጫ መሳጮቹን ማቅዝባኛ ይገደባሉ። `LazySpscRing` `RawQueue` ብቻ ያሟላል፤ ከዚያ በሌላኛው ወሰን-ያላት ሉብ፣ ልጥፍ-አንድ ኪው እና ክፍል-ኪው `RawSelectQueue` ይሞላሉ፣ ለመምረጫ ሁለት-ሳሌ መውሰድ የሚያገለግሉት።

### ወሰን-ያላት ሉብ

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: ይህ ምሳሌ ብቸኛው አመሳሪ እና ጠቃሚ ነው።
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

ሙሉ ማሠራት ያለው ቅጽ `examples/queue_basic.rs` ውስጥ ይገኛል (ፍጹም ልጥፍ-አንድ ማስተላለፊያን እና ክፍል-ኪውንም በአንድ ጊዜ ያሳያል)።

`SpscRing::new(cap)`፣ `LazySpscRing::new(cap)`፣ `MpscRing::new(cap)` እና `MpmcRing::new(cap)` ሎጂካዊ አቅሙ `cap` የሆነ ኪው ይፈጥራሉ።

`SpscRing` እና `LazySpscRing` `unsafe push_batch` እና `unsafe pop_batch` ይሰጣሉ፤ `MpscRing` `unsafe pop_batch` ይሰጣል (ተደጋጋሚያን ብቸኛው ጠቃሚ መሆን አለባቸው)። SPSC `unsafe pop_batch_mapped` ማገማገሚ ክሎስ ሲፈውስም (panic) ጠቃሚ አርጉ ይቀጥላል፤ ወሰዱ ልጥፎች እንደገና አይነበቡም፤ ማገማገሚ ክሎስ ወደ ተመሳሳይ ሉብ መመለስ ማድረስ አይችልም። `LazySpscRing` በየመጀመሪያው መጻፊያዶህ ልጥፍ-ርዝማን አያዋስንም፤ `is_allocated` ሁኔታውን ያሳያል።

`MpscRing` እና `MpmcRing` ውስጣዊ ትኬት-ሉብ `TurnRing` ይፋራሉ፤ በትኬት ቁጥር ልጥፍ-ቦታ ይፈላሉ፣ `Release` ልጥፍ-ጠር በመጠቀም ንጥረ-ሥሮችን ያውጣሉ እና ተመጣጣኝ-አል ግድግዳ (አመሳሪ ቀላል ግድግዳ፣ መቁረጫ ጎን ከባድ ግድግዳ) ያጣጥማሉ፣ ከመምረጫ ክፍት-ኪው መፈተሽ ጋር ሲያጣጥም፤ `MpscRing` ጠቃሚ ፍጫ ራሱን ብቻ ካሽ ቁጥር ይጻፍል፣ CAS አያካሄድም።

### ልጥፍ-አንድ ማስተላለፊያ እና ክፍል-ኪው

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: ይህ ምሳሌ ብቸኛው አመሳሪ እና ጠቃሚ ነው።
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`፣ `OneMpsc::new()` እና `OneMpmc::new()` አቅም አይቀበሉም፤ ሎጂካዊ አቅም ለ 1 ቋሚ ሲሆን ሁኔታ እና ልጥፍ በመግለጫው ውስጥ በቀጥታ ይያያዛሉ።

`SpscSeg::new()`፣ `MpscSeg::new()` እና `MpmcSeg::new()` ወሰን-ያልላት ኪው ይፈጥራሉ። `push` ጉድል አይመልስም፣ ግን `unsafe` ሲሆን ተደጋጋሚያን ብቸኛው አመሳሪ መሆን አለባቸው፤ `try_pop` ሁለፎት ብቸኛ ጠቃሚ ያስፈልጋል። `trim_spare` በደረጃ ማከማቻ ውስጥ ያሉ ክፍሎችን ይለቃል እና ቁጥራቸውን ይመልሳል።

### ማቅረብ፣ ማጓደድ እና መቁረጥ

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// ተላጣጭ፦ ግቡ ሲነቃ true ይመልሳል፣ ሲስተም ማድረስ አያስፈልግም፤ በመንገድ ያለው ማቅረብ ካልተረጋገጠ ራሱ ሲስተም ማድረስ ያስጀምራል
let already_awake = flag.mark_notified();
// ግብ ወደፈደፋ፦ IDLE ያሳያል፣ ከእሱ ጋር ትግል ያደርጋል ማቅረብ ካለ መጠን ይመልሳል
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

ሙሉ ማሠራት ያለው ቅጽ `examples/wake_backoff.rs` ውስጥ ይገኛል።

`AwakeFlag` `new` `AWAKE` ሁኔታ ይመልሳል፤ `set_awake` ታግብባህ ማወቅ ይስረዝ ይገልጣል፣ `reset_to_idle` ከመተኛባት በፊት `IDLE` ያሳያል። `mark_notified` ማቅረብ ይመዝግባል እና በዚህ ጊዜ ሲስተም ማድረስ እንደሚያስፈልግ ይረጋግጣል፦ ግቡ ሲነቃ ትክክል ይመልሳል፤ `NOTIFIED` ቦታ ብቻ ሲሆን ሌላ ተላጣጭ ማድረስ በመንገድ መጠቀስ ይነግራል፣ ፊት በወሰን-ያላት ስፒን ኢልድ ማሳተር ለማረጋገጥ፤ ግቡ ወደ `AWAKE` ሲቀየር ለገብቷ መድረሻ ተብሎ ይቆጠራል፣ ጭምቅ ሲመለስ እንደገና ጭምቅ አድርጎ ፈላማ ይመልሳል፣ ተደጋጋሚያን ሲስተም ማድረስ ያስጀምራል።

`BackoffCfg::new(spin_limit, yield_limit)` በጀቱን ይምስጫል፤ `Backoff::new` አሁን ያለው ጠቅላዊ ውጥረት ይጠቀማል፣ `with_cfg` ግልጽ ውጥረት ይጠቀማል፣ `with_profile` ከ `HardwareProfile` የሚገመት የስፒን እና የኢልድ ጥልቀትን ይቀበላል፣ `for_selector_wait` ለመምረጫ መደብቅ-ጠባብ ይሠራል። `spin`፣ `snooze`፣ `yield_now` ተከታታዩን ይጠናቀቃሉ፣ `is_done` በጀት መጨረሱን ያሳያል፣ `reset` ከዜር ይጀምራል። `set_cfg` የፕሮሰስ ደረጃ ውጥረት ይጥጋል፣ `active_cfg` የሚሠራ ውጥረት ይመልሳል።

`hio_queue::park` ሞጁል `wait`፣ `wait_timeout`፣ `wake_one` እና `wake_all` `AtomicU32` ይቆጣጠራሉ። `Doorbell` `arm`፣ `ring`፣ `disarm`፣ `is_armed`፣ `wait_if_armed` እና `park_until` ይሰጣል።

### መሠረታዊ ኪው መገቢ-መውጫ

`RawQueue` `Item` እና `IS_BOUNDED` ያወያል፣ እና ቀጥሎ ያሉትን ሜሎዶች ይሰጣል፦

- `unsafe try_push_ptr`፦ ከአጥቢ አንድ ንጥረ-ሥር ያንቀሳቀሳል፤ በተሳካ ጊዜ ባለቆጣቢነቱ ወደ ኪው ይተላለፋል።
- `unsafe try_push`፣ `unsafe try_push_one`፦ በአቅጣጫ ማስገባት፣ ሲያጣ ዋጋውን ይመልሳል፤ ተደጋጋሚያን ለዚያ ኪው የተፈቀደ አመሳሪ መሆን አለባቸው። `try_push_one` አንድ ጊዜ ብቻ ይፈትሻል፦ ሙሉ ሉብ ወዲያውኑ ይጎዳል፣ ዳቱ ማስገባት-ፍጫ የሚያጸራ ወሳኝ ስፒን አይሠራም፣ ለአስዊ ማስገባት እና `try_send` ራስ-እንቅፋት በጀት ይገዳዳሉ።
- `unsafe try_pop`፣ `unsafe try_pop_final`፦ ንጥረ-ሥር መውሰድ፤ ተደጋጋሚያን ለዚያ ኪው የተፈቀደ ጠቃሚ መሆን አለባቸው፣ ሁለተኛው ለጠባብ እና መምረጫ መንገድ እንደገና ማረጋገጥ ይሠራል።
- `len`፣ `cap`፣ `is_empty`፣ `is_full`፦ ርዝማኔን እና አቅምን ማጥያት፤ ወሰን-ያልላት ኪው `cap` `None` ይመልሳል።

`RawSelectQueue` `Token` እና `CLAIM_ON_SELECT` ጨምሯል፣ እና፦

- `unsafe try_select`፦ ቀጣዩ ማንባት-ተች ንጥረ-ሥርን ለመምረጥ ይሞክራል እና token ይመልሳል፤ `CLAIM_ON_SELECT` ትክክል ሲሆን በተጨመረ ልጥፍን ያግኛል።
- `unsafe read_token`፦ በ token መሠረት ንጥረ-ሥርን ያውጣል።
- `unsafe drop_token`፡ አልተነበበም የሆነ የቦታ ሞገስ token ይያል፤ `CLAIM_ON_SELECT` እውነት ሲሆን መጠራት ያስፈልጋል።

`MpmcRing`፣ `OneMpmc`፣ `MpmcSeg` እና `MpmcShardSeg` ለ `CLAIM_ON_SELECT` እውነት ናቸው፤ ካለቁ መፈጸሞች ደግሞ ወሳኝ ናቸው።

`CachePad<T>` ዋጋውን በcache-line ወሰን ላይ ያስተካክላል፣ `CachePad::new` ለመገንባት ይጠቀማል፣ አስፈልጎ መስኮች ዋጋውን በቀጥታ ይሸኑ።

### ክሮስ-ፕሮሰስ መጠበቅ

`OsSharedPark` የ `hio_trait::SharedPark` `wait_u32`፣ `wake_one` እና `wake_all` ያስፈጽማል። macOS በ `dlsym` `os_sync_wait_on_address` ያገኛል፣ Linux `FUTEX_WAIT_BITSET` እና ጠቀሰኝ-ሰዓት መጨረሻን ይጠቀማል፣ Miri በሂደት ውስጥ ሰንጠረዥ ይጠቀማል፤ ካለቁ ስርዓቶች `Unsupported` ያመሩታሉ። የሂደት ውስጥ ሰንጠረዥ በአድረስ ሁሽ መጋፋት በጥቅል ይገናዛል፣ `wake_one` ጥቅል በሙሉ ያብራል፣ በጥቅሉ ውስጥ ካለቁ ጠባቂዎች ገደብ ዋጋቸውን ለሁለተኛ ጊዜ ሲፈትሹ እንደገና ይጠበቃሉ፣ የተፋለሉ አድሪሶች ከመብራት አያጣም።

`ShmParkTable<BUCKET>` በተጋራ መሬት ጭዋ ላይ ያለ የጠባቅ መገመጋጋት ሰንጠረዥ ነው፣ `magic`፣ `region_hash` እና `wait_cnt_li` ያካትታል፣ `init_in_place(region_hash)` ሙሉ ዘዴ ለማጠቃለል ይረዳል። በእያንዳንዱ ጥቅል ውስጥ ለጊዜ epoch በላይ 16 ቢት፣ አሁን epoch ጠባቅ መገመጋጋት በታች 16 ቢት ይቆጠራል። የWindows ክሮስ-ፕሮሰስ መጠበቅ በ `epoch & 15` 16 ሚና-ተሰየሙ ሲግናሎችን ይሽገግጋል፣ በአንድ ጥቅል ውስጥ የተለያዩ አድሪሶች አንዱ ሌላውን ከመብራት አያንቆቅሉም።

`ShmParkCtx::new(table, base_addr)` ጠባቅ ሰንጠረዥን ከአሁኑ ሂደት ካርታ-መሰረት ጋር ይያያዛል፣ `rel_offset` ኤቴማ-አድሪስን ወደ ካርታ ውስጥ ነፃ ቦታ ያቀይረዋል። በWindows ውስጥ ይህ ዋና-ቦታ የክሮስ-ፕሮሰስ መጠበቅ ያከፈቱ ሚና-ተሰየሙ ሲግናሎችን ቅጥሮችን ይይዛል፣ ከዋና-ቦታ ጭጋግ ሲጠናቀቅ በጋራ `CloseHandle` ይጠናቀቃል፣ ለሂደት ደረጃ ዘላለያዊ ካሺያ ደግሞ አይጠፋም።

### የተጋራ መቀመጫ ዙር እና የገጽ ስርዓት

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

ሙሉውን ለማስጀመር ዝግጁ የሆነ ወገን በ `examples/shm_ring.rs` ውስጥ ይገኛል።

`ShmSpscRing` እና `ShmMpscRing` የተጋራ መሬት መሰረቱ ቢያንስ በ128 ባይት ወሰን አስተካክቶ አለ፣ `ShmRingHdr`፣ `ShmProducerLine`፣ `ShmConsumerLine` በቀጥታ ለነፃ ቦታ 0፣ 128፣ 256 ላይ ይገኛሉ። ሁለቱም ዙሮች የሞልግ ንድፈ-ሐሳብ `Copy` ይጠይቃሉ፤ `ShmPagedSlab` `ShmPlain` ይጠይቃል፣ ማለትም ባዶ የሌሎ፣ የአድሪስ የሌሎ እና ማንኛውንም ቢት-ምዕራፍ ያረጋግጣል የሆነ `Copy` ንድፈ-ሐሳብ፣ ስካላር እና አርሬይ አስከትል። `usize` እና `isize` በሁለቱም ጎኖች ተመሳሳይ ቃል-ላይነት ሲሆን በአንጸባራቂ ስርዓት በተጋራ መጠቀም ግን ቋሚ-ላይነት ንድፈ-ሐሳብ ማስተካከል ያስፈልጋል።

`#[repr(C)]` የተገልጸ ስትረን ቢያንስ ባዶ የሌላሁ መስኮች ሲሆኑ በብሄት ራሱ ሊያስፈጽማል፦

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: መስኮች በቀጥታ ሲገናኙ ባዶ የሌለው፣ የኢንቲጀር ቢት-ምዕራፍ ሁሉም ይረጋግጣል።
unsafe impl ShmPlain for Row {}
```

ግንባታ እና መገባጠም፦

- `required_byte_len(cap)` ትክክለኛ የባይት ብዛት ይመልሳል።
- `init_in_slice` በተጻፍ-ብቻ ጭቀዳ ውስጥ ያስጀምራል።
- `unsafe init_raw` በግድ-ካርታ አድሪስ ላይ ያስጀምራል።
- `unsafe attach_raw` እና `unsafe attach_shm` በተጀመረ ካርታ ላይ ይገናጃሉ፤ `attach_shm` `hio_trait::ShmRegion` ይቀበላል።

`ShmSpscRing` `try_push`፣ `push_batch`፣ `try_pop`፣ `pop_batch`፣ `len`፣ `is_empty`፣ `is_full` እና `cap` ይጣጣራል። `ShmMpscRing` `try_push`፣ `try_pop`፣ `len`፣ `is_empty` እና `cap` ይጣጣራል።

SPSC ዙሮች የሚያመርቱ እና የሚመጡ ሁኔታዎችን ይገልጻሉ፣ ለእያንዳንዱ የሥራ ሂደት PID አንድ ዙር መጠቀም ዝግጁ ነው። MPSC ዙሮች የሚያመርቱ በሚያምኑ መሰረት ይቀራረባሉ፦ አሰሪው `tail` ሲያዝ ቢያደስታ፣ `slot.turn` ከመስጠቱ በፊት ሲቆም፣ ማግኛው በያልተጠናቀቀ ቦታ ላይ ይቆያል።

`ShmPagedSlab<T: ShmPlain>` በቋሚ ኤስ-ገድ ካርታ ውስጥ ቦታ ይከፍላል፣ `required_byte_len(page_cnt, slot_per_page)`፣ `init_in_slice`፣ `unsafe init_raw`፣ `unsafe attach_raw`፣ `capacity`፣ `alloc`፣ `update`፣ `free`፣ `try_read_snapshot` እና `for_each_live` ይጣጣራል።

`update` የሶስ-ገድ ክፈተታ ሲጠፋ ቦታው ወደ ገድ-ግጥም `TAG_LIVE` ሁኔታ ይመለሳል፣ ክፈቶው አልተቀየረም፣ ጥሩ ቅጥር ይቀጥላል። ቅጠሮ-ተገኛ ቦታ በዘፈ-ገድ `free` የተጠፋ ቢት-ገላጭን ይተኛል።

መጻፊያው በ `alloc` ወይም `update` መሃል ሲቆም ቦታው ለዘላለሽ በመጻፊያ ሁኔታ ይቆያል፦ `free`፣ `update` እና `try_read_snapshot` ሁሉም ለእሱ አልሠራም፣ ቦታውም እንደገና አይከፈልም። የዙር ጎን የሚቆሙ ወደ `src/shm_ring.rs` የሞዱል ሰነድ ውስጥ ተጽፉ ያለው፣ የslab ጎን ደግሞ ከዚህ ገጽ አንድ ነው።

የቦታ ሁኔታዎች `TAG_FREE`፣ `TAG_WRITING`፣ `TAG_LIVE`፣ `TAG_RETIRED` ትርጉማ ሲደርስ `SHM_GEN_MAX` ላይ በዘላለሽ ግብጽ ይቀራል። `ShmHandle` ገጽ ቁጥርን፣ ቦታ ቁጥርን እና ወገን ይቅበል፣ `new`፣ `page_idx`፣ `slot_idx`፣ `r#gen`፣ `to_u64` እና `from_u64` ይጣጣራል።

`ShmError` `BadMagic`፣ `VersionMismatch`፣ `KindMismatch`፣ `LayoutMismatch`፣ `Unaligned`፣ `BufferTooSmall`፣ `InvalidCap` እና `SlabFull` ያካትታል። `ShmSlabHdr` የተሰጠ የslab ጭዋ ስትረን ነው፤ የቦታ ስትረን ውጭ አይወጣም።

## የፍጥነት ግምታዊ ዝርዝር

${ ./bench/detail.md }
