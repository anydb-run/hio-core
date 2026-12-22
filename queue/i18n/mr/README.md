# hio_queue

hio चालत्यावेळीचा लॉक-फ्री क्यु आणि क्रॉस-प्रोसेस शेअर्ड मेमरी घटक. यामध्ये बॉन्डेड रिंग, क्षमता 1 हँडऑफ, अनबाउंड्ड सेगमेंटेड क्यु, तसेच शेअर्ड मेमरी मॅपिंगवरील रिंग व पेज्ड स्लेब उपलब्ध आहेत. वेकअप बाजूस त्रि-अवस्थित फ्लॅग, टोपोलॉजी-जागरूक बॅकऑफ, इन-प्रोसेस ऍड्रेस वेटिंग, तसेच क्रॉस-प्रोसेस futex व wait-on-address ड्रायव्हर उपलब्ध आहेत.

क्यु स्वतः फक्त ऍटॉमिक ऑपरेशन्स वापरते; पार्किंग व वेकअप प्लॅटफॉर्म सिस्टम कॉल द्वारे जातात, ऍड्रेस वेटिंग प्रिमिटिव्ह नसलेल्या सिस्टमवर इन-प्रोसेस कंडिशन व्हेरिएबल बक्रेट टेबलवर फॉलबॅक होते. इन-प्रोसेस रिंग, सिंगल-स्लॉट व सेगमेंटेड क्यु एकाच `RawQueue` इंटरफेसवर आश्रित असून, सेलेक्टर व वेटिंग लॉजिकला विशिष्ट क्यु प्रकाराची फरक नोंद करणे आवश्यक नाही.

## कामगिरी मूल्यमापन

${ ./bench.md }

## मुख्य वैशिष्ट्ये

- Cache line isolation: `CachePad` लक्ष्य architecture च्या cache line नुसार align करते (x86_64, aarch64, arm64ec, powerpc64 साठी 128 bytes), producer व consumer cursors वेगवेगळ्या cache lines वर असतात, false sharing टाळण्यासाठी.
- Bounded ring: `SpscRing`, `MpscRing`, `MpmcRing` च्या slot arrays logical capacity नुसार layout होतात, ticket numbers प्रत्येक rotation मध्ये वापरले गेले नसलेले trailing positions skip करतात, producer fast path वर consumer cursor वाचत नाही. `SpscRing` व `LazySpscRing` batch push व pop समर्थन करतात, `MpscRing` batch pop समर्थन करते; `LazySpscRing` पहिल्या write पूर्वी slot memory allot करत नाही.
- Single-slot handoff: `OneSpsc` single-slot व atomic status word वापरतो, `OneMpsc`, `OneMpmc` dual-slot व ticket numbers वापरतात; logical capacity स्थिरपणे 1, storage inline, heap memory allot करत नाही.
- सेगमेंटेड क्यु: `SpscSeg`, `MpscSeg`, `MpmcSeg` ची क्षमता बिमर्याद आहे, संदेश ब्लॉक-द्वारे संघटीत असून, वाचलेले ब्लॉक स्पेअर पूलमध्ये जातात, स्थिर स्थितीत अलोकेशनरची पुनरावृत्ती होत नाही.

  ब्लॉकमधील प्रत्येक स्लॉटला `WRITE`, `READ`, `DESTROY` स्थिती असून, शेवटचा वाचक संपूर्ण ब्लॉक वसूल करतो.

  उत्पादक CAS ने टिकट नंबर खालतो; ब्लॉकमधील शेवटचा उपलब्ध स्लॉट खालणारा उत्पादक व्हॅल्यू लिहण्यापूर्वी नक्कल ब्लॉक इंस्टॉल करतो, त्यामुळे ग्राहक नक्कल ब्लॉक शोधताना वसूल केलेल्या ब्लॉकवर जात नाही.

  `MpscSeg` च्या ग्राहकांनी फक्त प्रकाशित स्लॉट वाचतात; `MpmcSeg` च्या ग्राहकांनी आधी टिकट नंबर खालून, नंतर संबंधित उत्पादकाने व्हॅल्यू लिहिण्याची प्रतीक्षा करतात.

  अनबाउंड्ड MPMC मध्ये उत्पादक थ्रेडनुसार शार्ड केलेली `MpmcShardSeg` आहे: प्रत्येक लेन ही स्वतंत्र सेगमेंटेड क्यु असून, प्रत्येक स्वतःचा संपूर्ण वसुली प्रोटोकॉल ठेवते, उत्पादक व ग्राहक एकाच टिकट-रेखांवर स्पर्धा करत नाहीत, ग्राहक `used` बिटमॅपनुसार फक्त वापरलेल्या लेन्स स्केन करतात.

  लेन्स आवश्यकतेनुसार इंस्टॉल होतात, प्रत्येक लेन स्वलिक स्पेअर ब्लॉक कॅश करते; वापरलेल्या नसलेल्या लेन्सना संदेश ब्लॉक नसतात.
- Wake flag: `AwakeFlag` `IDLE`, `NOTIFIED`, `AWAKE` tri-state maintain करते; `mark_notified` target जाग्या असताना direct परत करते, दुसऱ्या sender चा wake-up अजून in-flight असताना पहिले claim settle होईपर्यंत वाट पाहतो, withdraw झाल्यास पुन्हा claim करून system call trigger करते, `reset_to_idle` sleep सह competition असलेला wake-up परत करतो, lost wake-up टाळण्यासाठी.
- Unified sleep gate: `SleepGate` gate state, cache line padding व `light_barrier` / `heavy_barrier` pair एकत्र ठेवते, selector, runtime core व UI loop साठी shared. State `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: claim नंतर first `PENDING` वर थांबतो, wake-up successful तर `SIGNALED` set करतो, failed तर `ARMED` मध्ये परत, त्यामुळे in-flight claim पाहणारी party त्या settle होईपर्यंत वाट पाहतो, delivered नसलेला wake-up notified असे समजत नाही. `AwakeFlag` wake-up fail झाल्यास `NOTIFIED` bit withdraw करते, retry मध्ये स्वत�च्या पिछल्या mark ने blocked होत नाही.
- एकदात्मक हँडऑफ: `oneshot` एकदा `fetch_or` द्वारे व्हॅल्यू व वेकअप प्रकाशित करते, ग्राहक बाजून एकादा वाचून घेता येते; असिंक्रोनस वेकर इनलाइन ठेवलेला असून, पुनरावृत्ती पोलिंगमध्ये पुनरावृत्ती क्लोनिंग होत नाही, असिंक्रोनस पोलिंग, नॉन-ब्लॉकिंग रिसेप्शन, ग्राहक बाजून कॅन्सलेशन व drop-आधारित क्लोजर सपोर्ट होते.
- Backoff व parking: `Backoff` व `BackoffCfg` spin, yield दोन-स्तरीय budget नुसार advance करतात, default values architecture व available CPU count नुसार निवडले जातात, `set_cfg` global config override करू शकते. `park` module in-process `wait`, `wait_timeout`, `wake_one`, `wake_all`, आणि paired asymmetric barrier `Doorbell` प्रदान करतो.
- Raw queue interface: `RawQueue` push, pop, length व capacity query एकत्रित करते; `RawSelectQueue` `try_select` ने token घेते, `read_token` ने element move करतो, MPMC implementation select stage मध्ये slot claim करते.
- Shared memory header च्या layout fingerprint local FNV-1a ने compute होते, shared ring व slab hash library वापरत नाहीत; `ihash` फक्त Windows named semaphore wait table cache साठी वापरले जाते.
- क्रॉस-प्रोसेस वेटिंग: `OsSharedPark` ने [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) चे `SharedPark` अंशभारित करते, macOS वर `os_sync_wait_on_address` वापरतात, Linux वर `FUTEX_WAIT_BITSET` व मोनोटोनिक क्लॉक डेडलाइन वापरतात. `ShmParkTable` व `ShmParkCtx` वेटिंग कंटाउट टेबल शेअर्ड मॅपिंगमध्ये ठेवतात आणि मॅपिंग बेस ऍड्रेसनुसार ऑफसेट काढतात.
- Shared memory ring व slab: `ShmSpscRing`, `ShmMpscRing` internal pointers mapping base address साधी relative byte offset म्हणून represent करतात, वेगवेगळ्या processes च्या वेगवेगळ्या virtual addresses वर attach करता येतात; `ShmPagedSlab` fixed pages, bitmap व generational seqlock ने snapshot read प्रदान करतो.

## Feature gating

- `default`: `std` व `shm` दोन्ही सक्षम करते.
- `std`: `hio_trait/std`, `thiserror?/std`, `libc` व (फक्त Windows टार्गेटसाठी) `ihash` हे देखील सक्षम करते. नवीन इन-प्रोसेस ऍड्रेस वेटिंग व डोरबेल (`park`, `Doorbell`, `OsSharedPark`), `oneshot` एकदात्मक हँडऑफ, `ShmError` ते `std::io::Error` मध्ये रूपांतरण, तसेच CPU संख्यानुसार बॅकऑफ कॉन्फिगरेशन डिटेक्शन; Windows वरचे नेम्ड सिग्नलसेमेट वेटिंग टेबल `ihash` वापरते.
- `shm`: `thiserror` आणते. नवीन `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` व `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX`.
- `spin-stats`: `std` देखील सक्षम करते. नवीन थ्रेड-लोकल बॅकऑफ व इनफ्लाइट वाचणी कंटाउटर्स (`spin_stat::Stats`, `take` व `record_*`), मोजमाप टूल्सला वेटिंग थ्रेडकडे वाट्याला देण्यासाठी; सेलेक्टर कंटाउटर्स `hio_chan::spin_stat` मध्ये आहेत. डिफॉल्ट बंद, सक्षम केल्यास प्रत्येक बॅकऑफ टप्प्यावर काही इन्स्ट्रक्शन्स अधिक.

`std` बंद केल्यास (`--no-default-features`) संपूर्ण पॅकेज `#![no_std]` + `alloc` ने कंपाईल होते: इन-प्रोसेस रिंग, सिंगल-स्लॉट क्यु, सेगमेंटेड क्यु, `Backoff`, `AwakeFlag` व `ShmParkTable`/`ShmParkCtx` आणखी उपलब्ध असून, बॅकऑफचा रिअल्यूड टप्पा `core::hint::spin_loop()` मध्ये क्षीण होतो, बार्ियर शुद्ध हार्डवेअर `fence` द्वारे जातात; `park`, `Doorbell`, `OsSharedPark` व `std::io::Error` रूपांतरण काढले जाते. पुन्हा `shm` बंद केल्यास शेअर्ड मेमरी रिंग, शेअर्ड मेमरी स्लेब, `ShmError` व `thiserror` निर्भरता काढली जाते, यावेळी निर्भरता ड्रूमध्ये `std`, `libc` व `windows-sys` नसते.

## File layout

फक्त बाह्य पाठ-निर्देशानुसार संदर्भित अंशभारिततेला `pub mod` राहते (`backoff`, `barrier`, `park`, `spin_stat`); इतर मॉड्युल्स खाजगी असून, खुले घटक क्रेट रूटवर सपाट निर्यात होतात.

- `src/lib.rs`: module declarations, feature gating व public exports.
- `src/raw.rs`: `RawQueue` व `RawSelectQueue` traits.
- `src/pad.rs`: कॅश-रेखा संरेखन लॅप `CachePad`.
- `src/lap.rs`: Bounded ring च्या ticket operations व slot mapping.
- `src/heap.rs`: glibc खालील ऍलिगेशन बॅच कमी करणे, प्रत्येक मुक्त करण्यात `malloc_trim` ट्रिगर होणे टाळण्यासाठी.
- `src/shm_util.rs`: शेअर्ड खंडाचे संरेखन, लेआउट गणना व सीमा तपासणी सहाय्य.
- `src/spsc_ring.rs`: Bounded SPSC ring व lazy allocation variant.
- `src/mpsc_ring.rs`: Bounded MPSC ring.
- `src/mpmc_ring.rs`: Bounded MPMC ring.
- `src/turn_ring.rs`: `MpscRing` व `MpmcRing` हे दोन्ही वापरणारी टिकट रिंग, आंतरिक प्रकार, बाहेर निर्यात नाही.
- `src/seg_spare.rs`: सेगमेंटेड क्युमधील स्पेअर ब्लॉक पूल `SparePool` व ब्लॉक प्रोटोकॉल `SpareBlock`, आंतरिक प्रकार.
- `src/one.rs`: Capacity 1 च्या SPSC, MPSC, MPMC queues.
- `src/seg_spsc.rs`: अनबाउंड्ड SPSC सेगमेंटेड क्यु.
- `src/seg_mpsc.rs`: अनबाउंड्ड MPSC सेगमेंटेड क्यु, एकट्या टिकट साखळी, क्रॉस-उत्पादक ग्लोबल FIFO.
- `src/seg_shard.rs`: MPSC व MPMC शार्ड क्यु हे दोन्ही वापरणारी लेन तंत्र: थ्रेड लेन कॅश, इनिशियल इंस्टॉल टेबल, पहिली इंस्टॉल स्पर्धा, स्पेअर ब्लॉक वसुली, बिटमॅप स्कॅनिंग व नष्ट करणे (`std` फीचर).
- `src/seg_mpsc_shard.rs`: अनबाउंड्ड MPSC चा उत्पादक थ्रेडनुसार शार्ड केलेला व्हेरिएंट, प्रत्येक लेनला स्वतंत्र `MpscSeg`, एकाच थ्रेडमध्ये FIFO, क्रॉस-थ्रेड अक्रमिक (`std` फीचर).
- `src/seg_mpmc.rs`: अनबाउंड्ड MPMC सेगमेंटेड क्यु, एकट्या टिकट साखळी, क्रॉस-उत्पादक ग्लोबल FIFO.
- `src/seg_mpmc_shard.rs`: निर्बंधित MPMC चे उत्पादक-थ्रेडनुसार रॅक-विभाजित रूपांतर, प्रत्येक रॅकला स्वतंत्र `MpmcSeg`, वाचक सर्व रॅक स्कॅन करतो; एकाच थ्रेडमध्ये FIFO, थ्रेडंमधून अनुक्रमरहित (`std` फीचर).
- `src/awake.rs`: त्रि-अवस्थित जागणी फ्लॅग.
- `src/sleep_gate.rs`: Sleep gate `SleepGate`, in-flight claim state `PENDING` सह.
- `src/oneshot.rs`: One-shot single-value handoff `OneshotTx`, `OneshotRx` व `oneshot` (`std` feature).
- `src/backoff.rs`: Spin व yield backoff.
- `src/park.rs`: In-process address waiting, wake-up व doorbell (`std` feature).
- `src/barrier.rs`: जागणी सीमेवरील मेमोरी बॅरियर, चार गटांत विभाजित.
  - असममितीय जोडी: `light_barrier`, `heavy_barrier`, `light_barrier_free`. Linux ने expedited `membarrier` नोंदवले असता हट पाथला शून्य हार्डवेअर फेन्स, Windows वर `compiler_fence` चालतो व थंड पाथ `FlushProcessWriteBuffers` वापरतो; `light_barrier_free` स्थानिक हलक्या अर्ध्या भागाला हार्डवेअर फेन्स आवश्यक आहे की नाही हे सूचित करते, ज्यामुळे कॉलर दोन प्रोटोकॉलंमधून कडा निवडू शकतो.
  - सममितीय SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`.
  - RMW नंतरची प्रोबिंग सहाय्य: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`.
  - पार्किंग फेन्स: `park_fence`.
- `src/park_shared.rs`: Cross-process `SharedPark` driver (`std` feature) व `std`शिवाय उपलब्ध shared wait table.
- `src/shm_ring.rs`: Shared memory SPSC व MPSC ring (`shm` feature).
- `src/shm_slab.rs`: सामायिक मेमोरी पेजिंग स्लेब (`shm` फीचर).
- `src/spin_stat.rs`: थ्रेड-स्थानिक बॅकऑफ व inflight वाचणी मोजांक (`spin-stats` फीचर).
- `src/error.rs`: `ShmError` (`shm` feature).

## वापर व interface

प्रक्रियामधील रिंग, एकल-स्लॉट व खंडित क्यू `hio_queue::RawQueue` लागू करतात. ढकलणे व काढण्याच्या टोक-पद्धती `unsafe` आहेत: कॉलरने प्रत्येक क्यूसाठी अनुमत उत्पादक व वाचक संख्या सुनिश्चित करावी, SPSC मध्ये एक उत्पादक व एक वाचक, MPSC मध्ये अनेक उत्पादक व एक वाचक, MPMC मध्ये कोणतेही. `len`, `cap`, `is_empty` व `is_full` फक्त-वाचन कर्सर आहेत, सुरक्षित सामायिक करणे शक्य. `MultiProducer` व `MultiConsumer` मार्कर क्यूला अनेक उत्पादक किंवा वाचक परवानगी देतात; उच्च-स्तरीय चॅनेल यावर आधारित टोक-हँडलचे क्लोनींग मर्यादित करते. `LazySpscRing` फक्त `RawQueue` लागू करते; उरलेले बंधित रिंग, एकल-स्लॉट क्यू व खंडित क्यू `RawSelectQueue` देखील लागू करतात, निवडीकराच्या द्वि-प्रावस्था डेटा घेण्यासाठी.

### Bounded ring

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: हे उदाहरण एकमेव उत्पादक व वाचक आहे.
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

संपूर्ण चालू आवृत्ती `examples/queue_basic.rs` मध्ये पाहा (एकल-स्लॉट हस्तांतर व खंडित क्यू दोन्ही प्रदर्शित होते).

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` logical capacity `cap` असलेल्या queue तयार करतात.

`SpscRing` व `LazySpscRing` `unsafe push_batch` व `unsafe pop_batch` उपलब्ध करून देतात, `MpscRing` `unsafe pop_batch` उपलब्ध करून देतो (कॉलर एकमेव वाचक असावा). SPSC ची `unsafe pop_batch_mapped` मॅपिंग क्लोझ panic झाल्यासही वाचक कर्सर पुढे नेते; आधी घेतलेले स्लॉट पुन्हा वाचले जात नाहीत; मॅपिंग क्लोझ त्याच रिंगचा पुनः कॉल करू नये. `LazySpscRing` पहिल्या लेखनपूर्वी स्लॉट श्रेणी वाटा घेत नाही, `is_allocated` ही स्थिती सूचित करते.

`MpscRing` व `MpmcRing` आंतरिक टिकट-नंबर रिंग `TurnRing` सामायिक करतात, टिकट-नंबरानुसार स्लॉट ठेवतात, `Release` स्लॉट-स्टॅम्पद्वारे तत्त्व प्रकाशित करतात व असममितीय बॅरियर जोडतात (उत्पादक हलका बॅरियर, थांबलेल्या टासाकडे गुरुत्वीय बॅरियर), निवडीकराच्या रिकाम्या क्यू प्रोबिंगशी जोडी करतात; `MpscRing` च्या वाचक टोकात फक्त स्वतःचा कॅश शब्द लिहितात, CAS करत नाहीत.

### Single-slot handoff व segmented queue

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: हे उदाहरण एकमेव उत्पादक व वाचक आहे.
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` capacity घेत नाहीत, logical capacity स्थिरपणे 1, state व slot struct मध्ये inline आहेत.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` निर्बंधित क्यू तयार करतात. `push` अपयश परतत नाही, परंतु `unsafe` आहे, कॉलर एकमेव उत्पादक असावा; `try_pop` देखील एकमेव वाचक आवश्यक. `trim_spare` रिझर्व पूलमधील ब्लॉक मुक्त करून संख्या परतते.

### Wake-up, backoff व parking

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sender: target जाग्या असताना true परत, system call आवश्यक नाही; in-flight wake-up settle न झाल्यास स्वतः system call trigger करते
let already_awake = flag.mark_notified();
// Target loop: IDLE publish करते, त्यासह competition असलेला wake-up आहे का हे परत करतो
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

संपूर्ण चालू आवृत्ती `examples/wake_backoff.rs` मध्ये पाहा.

`AwakeFlag` च्या `new` `AWAKE` status परत करते; `set_awake` pending notification clear करते, `reset_to_idle` sleep पूर्वी `IDLE` publish करते. `mark_notified` wake-up record करून या वेळी system call आवश्यक आहे का हे report करते: target जाग्या असताना true परत; फक्त `NOTIFIED` bit असल्यास दुसऱ्या sender चा call अजून in-flight आहे, प्रथम bounded spin yield करून settle होईपर्यंत वाट पाहा, target `AWAKE` झाला तर delivered मान, claim withdraw झाला तर पुन्हा claim करून false परत, caller system call trigger करू.

`BackoffCfg::new(spin_limit, yield_limit)` budget specify करते; `Backoff::new` current global config वापरतो, `with_cfg` explicit config वापरतो, `with_profile` `HardwareProfile` नुसार derive केलेली spin व yield depth घेतो, `for_selector_wait` selector blocking wait साठी. `spin`, `snooze`, `yield_now` sequence advance करतात, `is_done` budget exhausted report करते, `reset` पुन्हा सुरू. `set_cfg` process-level config override करते, `active_cfg` active config परत करतो.

`hio_queue::park` module च्या `wait`, `wait_timeout`, `wake_one`, `wake_all` `AtomicU32` operate करतात. `Doorbell` `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` व `park_until` प्रदान करतो.

### मूलभूत क्यू इंटरफेस

`RawQueue` `Item` व `IS_BOUNDED` define करते, आणि खालील methods प्रदान करते:

- `unsafe try_push_ptr`: pointer मधून एक element move करतो, successful असताना ownership queue ला transfer होते.
- `unsafe try_push`, `unsafe try_push_one`: मूल्यानुसार ढकलणे, अपयश असताना मूल परतते; कॉलर त्या क्यूसाठी अनुमत उत्पादक असावा. `try_push_one` फक्त एकदा तपासतो: भरलेले रिंग तत्काळ अपयश, ब्लॉकिंग पाठवण्याच्या टोकावरील भरलेले रिंग प्रतिसाद-स्पीन चालवत नाही, असिंक पाठवणी व `try_send` स्वतः पुनःप्रयत्न बजेट ठेवण्यासाठी.
- `unsafe try_pop`, `unsafe try_pop_final`: तत्त्व काढणे; कॉलर त्या क्यूसाठी अनुमत वाचक असावा, वरले प्रतीक्षा व निवडी पाथींसाठी पुनःतपासणीसाठी.
- `len`, `cap`, `is_empty`, `is_full`: length व capacity query, unbounded queue च्या `cap` `None` परत करते.

`RawSelectQueue` `Token` व `CLAIM_ON_SELECT` जोडते, आणि खालील प्रदान करते:

- `unsafe try_select`: पुढील वाचनयोग्य तत्त्व निवडण्याचा प्रयत्न करून टोकन परतते; `CLAIM_ON_SELECT` सत्य असताना एकसिद्ध स्लॉट दाखोळतो.
- `unsafe read_token`: token नुसार element बाहेर काढतो.
- `unsafe drop_token`: वाचले नसलेला claim token discard; `CLAIM_ON_SELECT` true असताना call आवश्यक.

`MpmcRing`, `OneMpmc`, `MpmcSeg` व `MpmcShardSeg` मध्ये `CLAIM_ON_SELECT` सत्य आहे, उरलेली लागूकरणं जाली आहेत.

`CachePad<T>` मूल्य कॅश रेखाशीरे संरेखित करते, `CachePad::new` ने तयार, उभारलेले फील्ड आतील मूल्य थेट धरून ठेवते.

### क्रॉस-प्रक्रिया प्रतीक्षा

`OsSharedPark` `hio_trait::SharedPark` चे `wait_u32`, `wake_one` व `wake_all` लागू करते. macOS `dlsym` द्वारे `os_sync_wait_on_address` उलगडते, Linux `FUTEX_WAIT_BITSET` व एकानुक्रमी घड्याळ मुदत वापरते, Miri प्रक्रियामधील टेबल वापरते; इतर प्रणाली `Unsupported` परतते. प्रक्रियामधील टेबल पत्त्यानुसार हैश बकटमध्ये विभाजित होते, `wake_one` संपूर्ण बकट जागवतो, बकटमधील इतर प्रतीक्षकांनं स्वतःच्या मूल्याची पुनःतपासणी केल्यावर पुन्हा थांबतात, जुळवलेले पत्ते जागणी गमावत नाहीत.

`ShmParkTable<BUCKET>` ही सामायिक क्षेत्राच्या शिर्षकातील प्रतीक्षा-गणती तक्ती आहे, ज्यात `magic`, `region_hash` व `wait_cnt_li` आहे; `init_in_place(region_hash)` द्वारे प्रारंभिक रचना पूर्ण होते. प्रत्येक बUCKET च्या शब्दात फिरवा epoch जास्त 16 बिटांमध्ये व सध्याच्या epoch ची प्रतीक्षा-गणती कमी 16 बिटांमध्ये ठेवले जाते. Windows मध्ये प्रक्रियांमधील प्रतीक्षा `epoch & 15` नुसार 16 नामांकित सिग्नलॉगॅट रिस्टार्ट करतो; समान बUCKET मध्ये वेगवेगळ्या पत्यांमुळे एकमेकांची जागणे चोरी होत नाही.

`ShmParkCtx::new(table, base_addr)` प्रतीक्षा-तक्ती व सध्याच्या प्रक्रियेच्या मॅपिंग मूल-पत्त्याशी जोडतो, `rel_offset` अणू-पत्ता मॅपिंग-मध्यम ऑफसेटमध्ये रूपांतरित करतो. Windows मध्ये या संदर्भाने प्रक्रियांमधील प्रतीक्षा उघडलेल्या नामांकित सिग्नलॉगॅट हँडल धारण करतो, संदर्भ वियोजनासोबत एकत्र `CloseHandle` होतो; प्रक्रिया-स्तरीय अखंड कॅशिंग नसते.

### Shared memory ring व paged structure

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

पूर्ण कार्यक्षम आवृत्ती `examples/shm_ring.rs` मध्ये पाहिली जाऊ शकते.

`ShmSpscRing` व `ShmMpscRing` यांची सामायिक क्षेत्राची मूल-पत्ती किमान 128 बायट जुळणीशी असते, `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` अनुक्रमे ऑफसेट 0, 128, 256 वर आहेत. दोन्ही रिंग्सच्या घटक प्रकारासाठी `Copy` आवश्यक आहे; `ShmPagedSlab` ला `ShmPlain` आवश्यक आहे, म्हणजे padding नसलेले, pointer नसलेले व कोणतेही बिट-मॉडेल यशस्वी असलेले `Copy` प्रकार — स्कॅलर व अरे अंमलबजावणीत आहेत. `usize` व `isize` दोन्ही बाजूंच्या समान शब्द-रुपावर वापरले जातात; आरकितेटचरमधून सामायिक करताना निश्चित-रूप प्रकार वापरले पाहिजेत.

`#[repr(C)]` स्वयं-रचनाकृत संरचना फील्ड्समध्ये padding नसल्यास स्वयं-रचना करण्यास शक्य आहे:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// सुरक्षा: फील्ड्स पॅडिंगशिवाय घट्ट मांडलेली आहेत आणि पूर्णांकांचे सर्व बिटनमुने वैध आहेत.
unsafe impl ShmPlain for Row {}
```

Construction व attachment:

- `required_byte_len(cap)` exact byte count परत करते.
- `init_in_slice` writable slice मध्ये initialize करते.
- `unsafe init_raw` raw mapping pointer वर initialize करते.
- `unsafe attach_raw` व `unsafe attach_shm` initialized mapping वर attach; `attach_shm` `hio_trait::ShmRegion` घेते.

`ShmSpscRing` `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap` प्रदान करते. `ShmMpscRing` `try_push`, `try_pop`, `len`, `is_empty`, `cap` प्रदान करते.

SPSC ring producer व consumer state isolate करते, प्रत्येक worker process PID साठी एक ring वापरण्यास योग्य. MPSC ring producer trust करतात: producer `tail` claim केल्यानंतर, `slot.turn` publish पूर्वी crash झाला तर consumer त्या incomplete slot वर थांबतो.

`ShmPagedSlab<T: ShmPlain>` ठराविक पूर्व-मॅप केलेल्या क्षेत्रात स्लॉट्सचे वाटप करते आणि `required_byte_len(page_cnt, slot_per_page)`、`init_in_slice`、`unsafe init_raw`、`unsafe attach_raw`、`capacity`、`alloc`、`update`、`free`、`try_read_snapshot` व `for_each_live` उपलब्ध करून देते.

`update` मधील क्लोजर पॅनिक झाल्यास स्लॉट अद्यतनापूर्वीच्या `TAG_LIVE` स्थितीत पुनर्स्थापित होतो, पेलोड पुन्हा लिहिला जात नाही आणि जुनी हँडल्स वैध राहतात. आधीच वाटप झालेले स्लॉट्स, उशिरा आलेल्या `free` मुळे चुकून साफ झालेले बिटमॅप बिट्स दुरुस्त करतात.

लेखक `alloc` किंवा `update` च्या मध्यभागी क्रॅश झाल्यास तो स्लॉट कायमस्वरूपी लेखन-स्थितीतच राहतो: `free`、`update` आणि `try_read_snapshot` त्यावर नेहमीच अयशस्वी होतात आणि तो स्लॉट पुन्हा वाटला जात नाही. रिंगच्या बाजूच्या क्रॅश-सीमा `src/shm_ring.rs` मधील मॉड्यूल दस्तऐवजात लिहिलेल्या आहेत; स्लॅबच्या बाजूची सीमा म्हणजे हीच नोंद.

स्लॉटची स्थिती `TAG_FREE`、`TAG_WRITING`、`TAG_LIVE` आणि `TAG_RETIRED` या टॅग्सनी दर्शविली जाते; पीढी `SHM_GEN_MAX` इतकी झाल्यावर तो कायमस्वरूपी निवृत्त होतो. `ShmHandle` पृष्ठक्रमांक, स्लॉटक्रमांक आणि पीढी एकत्र पॅक करतो तसेच `new`、`page_idx`、`slot_idx`、`r#gen`、`to_u64` आणि `from_u64` उपलब्ध करून देतो.

`ShmError` मध्ये `BadMagic`、`VersionMismatch`、`KindMismatch`、`LayoutMismatch`、`Unaligned`、`BufferTooSmall`、`InvalidCap` आणि `SlabFull` यांचा समावेश आहे. `ShmSlabHdr` ही एक्सपोर्ट केलेली स्लॅब-हेडर संरचना आहे; स्लॉट संरचना बाहेरील वापरासाठी एक्सपोर्ट केलेली नाही.

## कामगिरी मूल्यमापन तपशील

${ ./bench/detail.md }
