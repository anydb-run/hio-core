# hio_mesh

የhio ምስጋሽ በኮሮች መካከል ያለው የመገናኘት ሥርዓጥ፣ ለጋዊ አኳሎ ብዙ-ኮር እና ዘር-ገዢ ምስጋሽ ጉዳዮችን ያገለግላል። ለእያንዳንዱ ኮር ጥምስሌት አንድ አቅጣጫዊ አንድ-አስተዋጽኦ አንድ-ተቀባይ መስመር ይጠብቃል፣ ለእያንዳንዱ ኮር ውጫዊ አስተዋጽኦች በባህሪ ገብተው ሊጻወቱ የሚችሉ ግቤት ይጠብቃል፣ እንዲሁም በቆይና ጫማ የኮር-ቁልፍ ንጋቶችን ያስተካክላል።

ከቻናሎችና ከኢንቦክሶች በላይ ሦስት ንዑስ ሥርዓቶች ይቀርባሉ፦ `SockDispatcher` ከመስማት ወገን የተቀበላቸውን ያልተያያዙ ሶኬቶች በጭነት መከፋፈል መሠረት ወደ እያንዳንዱ ኮር ይላካል፤ `SpawnHub` በኮር መሠረት ኢንቦክሶችን ይፈጥራልና ወደ worker እና client ይከፋፍላቸዋል፤ `SpawnClient::spawn_on` ደግሞ `!Send` futureን ወደ የተወሰነ ኮር ለመፈጸም ይላካል፤ `Sharded<T>` ለእያንዳንዱ ኮር በልዩ ትሬድ ላይ የ`!Send` አገልግሎት ኢንስታንስ ይይዛል፣ እንዲሁም በኮሮች መካከል የመጠየቂያ መግቢያ ይሰጣል። `Sharded` በቀጥታ በእያንዳንዱ ክፍል ውስጥ ያሉትን `SpawnInbox` እና የማንቃት ቦታ `WakeSlot` ይጠቀማል፤ `SpawnHub` ወይም `WakeMatrix` አይጠቀምም። እነዚህ መንገዶች የባለቤትነትን ብቻ ያስተላልፋሉ፣ የተልዋ ሁኔታን አይካፈሉም።

## ዋና ንቁ ነጥቦች

- በድግ ይከፈላል የሚለው አቅጣጫዊ SPSC ማትሬክስ፤ `MeshSpscMatrix::new(core_cnt, ring_cap)` `core_cnt²` የሆኑ `CachePad<LazySpscRing<T>>` መጀመሪያዎችን ብቻ ይከፈላል፣ የስፋት ወንበሮች ደረጃ በመጀመሪያው ጊዜ ብቻ ነው የሚከፈሉት። ያልተገክከሉ አቅጣጫዊ ጥንዶችና ያልተጠቀሙ ላይና-ገጽ-ወረቀቶች የስፋት ማህደር አይወስዱም። `CachePad` በ x86_64 እና aarch64 ላይ በ128 ባይት ይስስ፣ ተጠላገፉ አቅጣጫዊ ጥንዶች የካሹ ሥድስት አያመክሩም። ማትሬክሱ `!Sync` ሲሆን፣ `split` በኮር ብቸኛውን `CoreEndpoint` ይቆጣል፤ መገባዳግቡ `Send` ሆነ ግን `!Sync` አይደለም፣ ለእያንዳንዱ ወረቀት አንድ ላኪ ስፌተኛ እና አንድ ጣታዊ ስፌተኛ ብቻ እንደሆነ ያረጋግጣል።
- የተከፋፈለ ሳጥን-አልባ MPSC ኢንቦክስ፦ `MpscInbox<T>` እሴቶቹን በቀጥታ `hio_queue::MpscSeg<T>` ውስጥ ይቀምጣል፤ ከመጀመሪያው ጊዜ ከመግባቱ በፊት አይመድብም፣ በተረጋጋ ፍሰት ደግሞ 64 ቦታዎችን በቡድን ዳግም ይጠቀማል እና ሁለት ተጨማሪ ቦታዎችን ይጠብቃል፤ ለእያንዳንዱ መልእክት ሳጥን መፍጠርም አያስፈልገውም። ለመግባት በመጀመሪያ `pending_cnt.fetch_add(1, Release)` ይደረጋል፣ ከዚያም እሴቱ ይጻፋል፤ በእንቅልፍ ወሰን ላይ የሚደረገው ዳግም ምርመራ በሚለቀቅ ላይ ያለንን አካል አያሳስብም። `try_pop` ከወሰደ በኋላ `fetch_sub(1, Release)` ይደረጋል፤ ቦታው የተይዘ ሆኖ ገና ያልተለቀቀ አካል ሲያጋጥም ያለማቋረጥ መጠበቅ ሳይሆን ወደ ኋላ ይሰናበታል፤ `trim_spare` ደግሞ ተጨማሪ ቦታዎቹን መመለስ ይችላል። የአምራች ኃይሎቹ `MpscPush<'_, T>` እና `InboxTx<T>` ብዙ አምራቾች በጋራ እንዲጽፉ `Sync`ን ያሟላሉ፤ `InboxRx<T>` እና `MpscInbox` ደግሞ በአንድ ባይት ላይ የሚሰራ ለክ-አልባ የማንቃት ቦታ `InboxWaker` አማካይነት ያለ ምንም ምርመራ `recv_async` እና `drain_async` ይሰጣሉ።
- የቆይና ጫማ ንጋት：`CoreWakeGate<R>` በ`CORE_RUNNING`、`CORE_SLEEPING`、`CORE_PENDING`、`CORE_NOTIFIED` አራት ሁኔታዎች ሁለቱንም ወገኖች ያስተካክላል，ሁኔታ ማሽን `hio_queue::SleepGate` ይጠቀማል，ከአገልጋይ እና ካልተባበሩ hio ክፍሎች ጋር ተመሳሳይ Dekker ጫማ ይዘጋል。አስተዋጽኦ መልእክቱን በመጀመሪያ ይላካል，`light_barrier` ከተካሄደ በኋላ ሁኔታውን ይነቃል；`CORE_SLEEPING -> CORE_PENDING` ይህ ቸጋጋፊ ጫማ ብቻ `RemoteWake` ይጠይቃል ወደ ማዕከል ለመግባት，ኋላ ሰሪ ሲቀበል ወደ `CORE_NOTIFIED` ይለካል。በ`CORE_PENDING` ላይ ያገጠመ አስተዋጽኦ ይህ ግባብ እስኪያወቅ ድረስ ይጠብቃል，ወደ ግብ ማድረስ የሌላ ግባብን ክፍት እንዳይቆይ ያደርጋል；ንጋት ከጨረረ ጫማውን ወደ `CORE_SLEEPING` ይመልሳል，ቀጣይ አስተዋጽኦ（ወይም ጠቃሚ እንደገና ፈተነ）ንጋቱን እንደገና ይጀምራል。ተቀባይ `prepare_sleep` በመጀመሪያ ወደ ቆይና ሁኔታ ይገባል（ይህ ተግባር ሙሉ ልማዊ ጽሕፈት ማጠቃሎድን በራሱ ይሳባል），ከዚያ ሰንሰፊያውን እንደገና ይፈልጋል，በእርግጥ ስራ ከሌለ ብቻ መቆየት ይፈቀዳል；መቆየት ከተመለሰ በኋላ `finish_sleep` ይጠበቃል。`WakeMatrix<R>` ለእያንዳንዱ ኮር የተለየ የማስታወሻ መስመር ውጥ ያላ ክፍት ይጠብቃል，በ`new` በራሱ ሁኔታ ማቋቋም ይቻላል，በ`new_with_state` ደህና ከአገልጋይ `CoreState` መካፈል ይቻላል。
- የ`!Send` futureን በርቀት መፈጸም፦ `SpawnClient::spawn_on` የሚያስፈልጉት ገደቦች `F: AsyncFnOnce() -> T + Send + 'static` እና `T: Send + 'static` ናቸው፤ የቀረጹት አካባቢና ውጤቱ በትሬዶች መካከል ሊሻገሩ ይገባል። ቀረጹ በዒላማው ኮር ውስጥ የሚገነባው future `!Send` ሊሆን ይችላል፣ እንዲሁም `Rc`፣ `Cell` እና `RefCell`ን ሊይዝ ይችላል። ዒላማው ኮር ትሬዱ `CoreContext` ውስጥ ከገባ በኋላ ቀረጹን ይፈጽማል፣ futureውንም በ`try_spawn_local` ይሰራጫል፤ panic የተያዘና ወደ `MeshError::TaskPanicked` የተለወጠ ነው። ውጤቱ በ`RemoteJoinHandle<T>` ይመለሳል፤ ይህ ኃይል በ`hio_queue::Oneshot` ላይ የተመሠረተ ለክ-አልባ አንድ-እሴት መተላለፊያ ነው። ዒላማው ኮር ውጤቱን ሲለቀቅ ለክ አይጠቀምም፤ በመጀመሪያው ኮር፣ በሦስተኛ ኮር ወይም በውጭ አፈጻጸሚ ሊጠበቅ ይችላል። ኃይሉን መጣል ጥበቃውን ብቻ ያስወግዳል፣ ተልዕኮውን አይሰረዝም። ተልዕኮው መጀመሪያ ወደ ተራ ይገባል ከዚያም ይነቃል፤ ስለዚህ `spawn_on` `(RemoteJoinHandle<T>, Result<()>)` ይመልሳል፦ ውጫዊው ክፍል ተልዕኮው ወደ ተራ እንዳልገባ ያመለክታል፣ ውስጣዊው ክፍል ደግሞ ወደ ተራ የገባውን ተልዕኮ የማንቃት ውጤት ይገልጻል። ማንቃት ሲከሽፍ `MeshError::WakeFailed` ይመለሳል፤ ተልዕኮው አሁንም በኢንቦክሱ ውስጥ ሲሆን ኃይሉም ተግባራዊ ሆኖ ይቆያል። ጠያቂው `SpawnClient::notify`ን በመጠቀም ማንቃቱን እንደገና ከሞከረ በኋላ ኃይሉን እንደተለመደው await አድርጎ ውጤቱን ይወስዳል፤ እንደገና መላክ አያስፈልግም፣ ውጤቱም አይጠፋም።
- ሲሜትሪያዊ የክፍል ማከፋፈያ ኮንቴነር፦ `Sharded<T>` ለእያንዳንዱ ኮር በልዩ ትሬድ ላይ የ`!Send` አገልጋይ ኢንስታንስ ይገነባል፤ `invoke_on` / `invoke_on_all` / `map_reduce` በኮሮች መካከል ጥሪዎችን ያከናውና ውጤቶችን ያሰባስባሉ፤ `stop` መጀመሪያ ተልዕኮዎቹን ያጠራቅማል ከዚያም በቅደም ተከተል ይጠፋል። `invoke_on` አንድ ጊዜ ብቻ የማንቃት ምልክት ይልካል፦ ተልዕኮው በዚያ ክፍል `SpawnInbox` ላይ ከተጻፈ በኋላ፣ የክፍሉ ራሱ ሥር ማንቂያ የዒላማውን Future በአንድ ጊዜ ምልክት አድርጎ ዑደቱን ያነቃል፤ የክፍሉ ዑደት እና የማቆም ምልክት አንድን የውስጥ ሎክ-ነጻ የማንቃት ቦታ `WakeSlot` ይጋራሉ፤ አዲስ ማንቂያ ሲተካ የቀድሞው ማንቂያ ወደ ጡረታ ዝርዝር ብቻ ይጣልና የቦታው ሲጠፋ ነው የሚለቀቀው። የማስጀመሪያ መግቢያዎቹ በሦስት ደረጃዎች ናቸው፦ `start_with` በአንድነት መለኪያ ይጀምራል፣ `start_with_arg` ለእያንዳንዱ ኮር መለኪያ ይቀበላል፣ `start_with_enter` ድራይቨሩ ከተመሠረተ በኋላ ከሥራ ትሬዱ ጋር እስከ መውጣት ድረስ የሚኖር የመግቢያ ጠባቂ ይጫናል፤ `init`-ን እና ሁሉንም ጥሪዎች ይተካል። `start_with_enter_tick` የክፍሉ አፈጻጸም አሠራር የጥሪውን የሥራ ጊዜ የታይመር መለኪያ እንዲጠቀም ያደርጋል። `core_cnt`፣ `stop` እና `stop_blocking` በቅደም ተከተል የክፍሎቹን ብዛት እና አሲንክሮኒስ ወይም ሲንክሮኒስ ማጥፋትን ይጠይቃሉ።
- የሶኬት አስኳም፡ `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` የኮር ቁጥርን፣ የሪንግ ጥገኝነትን፣ የማስታወቂያ ማትሪክስን እና ምርጫ ፖሊሲን ያቀርጣል፤ `split` ለእያንዳንዱ ኮር አንድ `SockCorePort`፣ የሲጋብር `Arc<CoreLoadTable>` እና `Arc<WakeMatrix<R>>` ይሰጣል። `CoreLoadTable` ለእያንዳንዱ ኮር አንድ ካሽ-ሩ ሲንክረንት ያደረገ `AtomicU32` ነው፤ `SelectPolicy::PowerOfTwo` ሁለት ላጥፊ ንብቦችን ብቻ አድርጎ በቋሚ ጊዜ ዓላማ ይምረጣል፣ `RoundRobin` የፖርት ጥሩ ኩርሰር ይጠቀማል፣ `LeastLoaded` መስመራዊ ጥሳት ያደርጋል፤ የዘፈን ምንጭ `fastrand::Rng` ሲሆን ሚኒው በጠሪው ይሰጣል። እያንዳንዱ አስኳም ጀምሮ `OwnedConnGuard::acquire` የዓላማውን የጭነት ማዳቻ ይይዛል፤ ሪንጉ ጭጋፊ ሲሆን፣ ሲሰረዝ ወይም ሲዘጋ ከኢንቨሎፕ ማጥፊያ ጋር በራሱ ይመለሳል። ዓላማው ኮር በ `try_recv_from` ወይም `drain_inbox` ያሉ `AdoptedSock<S>` ይቀበላል፤ ሶኬቱ በሕይወት ሳለ የጭነት ቁጥር ይቀጥላል፣ ጊዜው ሲለቅ የዚህን ኮር ቁጥር በአንድ ይቀንሳል፣ ሌላ ገጣጠሚያ ሳይኖር ወደ ዜሮ ይመለሳል። `dispatch_to` በቀጥታ ወደ ያቀመጠ ኮር ያላካል፣ `try_recv_envelope_from` ጊዜ ያለውን `SockEnvelope<S>` ይመልሳል፤ `new_from_remote_li` በእያንዳንዱ ኮር የማስታወቂያ ሴክስ በቀጥታ አስኳም ይገነባል፣ `load_table` / `wake_gate` / `has_pending` ለሥራ ዘፈናት ማጥኑን ይደግፋሉ።

## የፋይል አቀማመጥ

- `src/lib.rs`፡ የሞዱል ገልጻይ፣ የክሬት መሠረት-ዳገም ማውጣት፣ የክሬት-ደረጃ ሰነድ እና የጠጠር-ጎህ lint ግዴታዎች።
- `src/error.rs`፡ `MeshError` የተፈጨ-ክፍል ማዕዘሞች እና `Result<T>` ስም-ተኪ።
- `src/spsc.rs`፡ `MeshSpscMatrix` እና ለእያንዳንዱ ኮር መገባዳግብ `CoreEndpoint`።
- `src/mpsc.rs`፡ `MpscInbox` እና የላኪ እጅ-ተቀባይ `MpscPush`።
- `src/wake.rs`፡ `CoreWakeGate` የአራት ጭንታ ጫንታ እና `WakeMatrix`።
- `src/spawn.rs`：`SpawnHub`、`SpawnClient`、`SpawnWorker` እና በ`hio_queue::Oneshot` ላይ የተመሰረተው `RemoteJoinHandle`。
- `src/sharded/`፣ `Sharded<T>` ሲሜትሪክ ሻርድ ውህጥ ሲሆን፣ የእያንዳንዱ ሻርድ ማስገባያ ሳጥን፣ የማንቃት ስሎት፣ የማስጀመር ሃንድሸክ፣ የማቆም ምልክት እና የሥራ ቀለበት የሕይወት ዑደት ይይዛል፤ የሥራ ቀለበቱ የስታክ የታችኛው ወሰን ከሩንታይም ጋር ይስማማል።
- `src/dispatch.rs`፡ `SockDispatcher`፣ `SockCorePort`፣ `SockDispatchSplit`፣ `SockEnvelope`፣ `AdoptedSock`፣ `CoreLoadTable`፣ `OwnedConnGuard`፣ `CoreSelector` እና `SelectPolicy`።
- `examples/spawn_dispatch.rs`፡ ርቀት-ገኛ `!Send` ፊውቸርና በኮር-መሠረት የሶኬት ማከፋፈሊያ ሙሉ ውስጣዊ ማሳያ።

## መጠቀም እና ገቢያ

ከታች ያለው ሙሉ ሊሰራ የሚችል ምሳሌ ለ `examples/spawn_dispatch.rs` ይመሳሰላል፦

```rust
//! በሥራ ኮር ላይ `!Send` future በመስራት፣ በmesh ኮሮች መካከል ውጊዎችን መከፋፈል።

#![expect(
  clippy::disallowed_methods,
  reason = "the example dispatches with real threads and a std mpsc channel"
)]
use std::{
  cell::Cell,
  error::Error,
  future::Future,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::{IoResult, RemoteWake};

/// በሩቅ የተፈጠረ ሥራ ኮር መቀበል።
const SPAWN_CORE: usize = 0;

/// ለመካፈያ አገዢ የሚሸጋገሩ ውጊዎች ቁጥር።
const CONN_CNT: usize = 16;

/// መካፈያ አገዢ የሚሸፍኑ ኮሮች ቁጥር።
const CORE_CNT: usize = 3;

/// ሉብስ አቅም፡ እያንዳንዱ የተከፋፈለ ውጊ ይገባል፣ በሰንሰፊያ መሟጦት ምክንያት ግዙፍ አይደሰቅም።
const RING_CAP: usize = CONN_CNT;

/// በእያንዳንዱ ዙር ሥራ ዘር የሚያደብር ተግባር እና ተልእክት ገደብ።
const BUDGET: usize = 32;

/// ሊንያር ውጊ መጋቢያ፡ `Copy` አይደለም፣ ስለዚህ በመከፋፈል ጊዜ እንደ እውነተኛ መግለጫ ይንቀሳቀሳል።
struct MockUnboundSock {
  /// የፋይል መግለጫን የሚተካ አንግል መለያ።
  fd_id: usize,
}

/// ከውጊ መለያ የተገኘ ግድስ ያለው የተባበረ ወላቂ ድረሰት።
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// በገደብ-አልባት መስመር የሚደገፍ የንጋት ቁልፍ።
///
/// በቆይና እንደገና ፍልጠት እና በሰንሰፊያ መካከል የሚላክ ንጋት በሰንሰፊያ ውስጥ ይቀራል፣ ስለዚህ
/// ሥራ ዘር በአስቀድሞ የተፈጸመ ክፍት ላይ አይጠጋም።
#[derive(Clone)]
struct ParkWake {
  /// የተሰንሰፈ ሥራ ዘርን ማስቀመጥ።
  tx: Sender<()>,
}

impl ParkWake {
  /// ሥራ ዘር የሚይዘውን የመቀበያ ጫፍ እና ተፈጥሯን ቁልፍ ማፍጠር።
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// ከመቆየት ገና አይጠቀምም ኮር ለቁልፍ ማፍጠር።
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> IoResult<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// የጠጣ ዘር ሰንሰፊያን የሚደምስስ አገልጋይ ተልእክት ንጋተኛ።
struct ThreadWake {
  /// በ `block_on` ውስጥ የተጠጋ ዘር።
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// በሚጠራ ዘር ላይ `fut` እስኪጠና ድረስ ማነሳሳት።
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// ለአንድ ኮር የተፈጠሩ ተግባራትን እና አገልጋይ ተልእክቶችን ለ `stop` እስኪቀረፅ ድረስ መቀላቀል።
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ባላይ ተግባራትን በመጀመሪያ ያሥራል፣ ከዚያም በቆይና ቆዳ ሙሉ ቅንጅት ውስጥ
    // ግቤትን እና አገልጋይ ሰንሰፊያን እንደገና ይፈልጋል፣ ከዚያ ብቻ መቆየት ይፈቀዳል።
    let may_park = worker.run_step(BUDGET, || ctx.has_queued());
    ctx.drive_budget(BUDGET);
    if may_park {
      if !ctx.has_queued() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep();
    }
  }
}

/// በ `SPAWN_CORE` ላይ `!Send` future ማሥራት እና ውጤትን ጠብቀን መጠባበቅ።
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // የውስጥ ደረጃው ውጤት፣ ተልዕኮዎችን ለማንቃት ወደ ተራ ውስጥ የገቡትን ውጤት ይዘግባል፤ ማንቃቱን እንደገና መሞከር ቢያስፈልግም፣ ሃንድሉ አሁንም ተግባራዊ ነው።
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // ሁለት `Rc<Cell>` አጎባቢያ ተለዋዋጮች በዚህን future ወደ `!Send` ያደርጋሉ፤ ሁለቱም በጭደት
      // ሥራ ኮር ላይ ብቻ ይፈጠራሉ እና ይጠቀሙ፣ በጭደት በሚጠራ ዘር ላይ አይደለም።
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // ቆየው ሥራ ዘርን ለቅ፣ ዙሩ በመቆረት ምልክቱን እንዲያያዝ።
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// በቀለል-ሁለተኛ ርጋና ምርጫ ውጊዎችን በመከፋፈል፣ የክብር መፍትሔ ማረጋገጥ።
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // ኮር 0 ጋቢዚ ይሆናል፡ እያንዳንዱ ውጊ በቀለል-ሁለተኛ
  // ፖሊሲ ይመረጣል፣ እና በግብ ኮር አቅጣጫዊ ሉብስ ይንቀሳቀሳል።
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // እያንዳንዱ ፖርት በራሱ ኮር ወደ ግሩብ የሚላኩ ውጊዎችን ያቀላቅላል።
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // የተቀበሉ ውጊዎችን ማስወገድ ሁሉንም ጠብቃዎች ይለቀቃል፣ እና የክብር ሰገር ወደ ዜሮ ይመልሳል።
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## የቅርጽ ንግግር

በኮሮች መካከል የመገናኘት ሥርዓጥ ሁለት ጋራ መንገዶች አሉ፦ አንድ ጋዊ ሰንሰፊያ ማካፈል፣ ወይም ለእያንዳንዱ ኮር ጥምስሌት የተለየ መስመር መፍጠር። ጋዊ ሰንሰፊያ ጋዊ ቅላጥ ያስፈልገዋል፣ ኮሮች ሲበዙ ውድረት ይጨምራል፤ የተለየ መስመር ውድረትን በሁሰተኛ ኮር መካከል ይገደባል፣ ነገር ግን `core_cnt²` ሉብሶች የሞቀ አኳሎ ግብብ በእውነተኛ የመገናኘት መጠን ከላይ ሊሆን ይችላል። `hio_mesh` የተለየ መስመር ብዶ-ቁልፍ ባህሪን ይቆጥራል፣ በተጣራ ወቅት ግን የሞቀ አኳሎ ክፍፋትን እስከ ጀምሩ ጽሕፈት ድረስ ይግዛል፦ ጥቅላ ብድረት `core_cnt²` ሉብስ ጫፎች እና `core_cnt` ንጋት ቆዳዎች ብቻ ነው፣ እውነተኛው ብድረት ከጋባች አቅጣጫዊ ጥምስሌቶች ጋር ይጨምራል። ክፍት ኮር ጥምስሌቶች ሞቀ አኳሎ አያከፍፍሉም፣ የማስታወሻ መስመር ውድረትም አያመጡም።

የቆይና ጫማ ንድ ሁለቱንም ወገኖች ብድረት አይነታማነት ያገጃል። አስተዋጽኦ ከእያንዳንዱ ማረግ ጋር አንድ ጊዜ `light_barrier` እና አንድ ጊዜ ሁኔታ ንቁርፎት ያከናወናል፣ `CORE_RUNNING` ወይም `CORE_NOTIFIED` ግብ ስርዓት ጥሪ አያነሳም፤ ተቀባይ ከእያንዳንዱ ሰንሰፊያ ጋር አንድ ጊዜ `heavy_barrier` ብቻ ያከናወናል፣ እና በቆይና ሁኔታ ወደ መግባቱ ከዛ የሰንሰፊያ እንደገና ፍልጠትን በመጠቀም የሚጠፋ ንጋት መስተጓጩን ይዘጋል። ከ `CORE_SLEEPING` ወደ `CORE_PENDING` ያገኘ አስተዋጽኦ ብቻ የኋላ ሰሪ ንጋት ይጠይቃል፣ ኋላ ሰሪ ሲቀበል ወደ `CORE_NOTIFIED` ይለካል፤ ውጣት ከተፈጠረ ወደ `CORE_SLEEPING` ይመልሳል፣ ቀጣይ አስተዋጽኦዎች ክፍት በሚገቡበት ብዛት ንጋቱን እንደገና ይጀምራሉ። በ `CORE_PENDING` ውስጥ ያለውን ክፍት የጎተመ አስተዋጽኦ ይጠብቃል እስኪያወቅ ድረስ፣ ስለዚህ «ግባብ ማግኘት ነገር ግን ገና ወደ ግብ ማድረስ የሌላ» ወደ ማወቅ እንዳይቆየ የጫማ ድንጋይ አይመጣም። ቆዳዎች ከኮር በገደፍ ማስታወሻ መስመርን ይሙማሉ፣ አንድ አስተዋጽኦ ክፍት አጎሪን አክሩ ኮር ቆይና ሁኔታ እንዳይቀልል አያደርግም።

የሶኬት ቦታ-ምረጫ ሁለተኛ-ጊዜ ጫካ-ምርጫ ይጠቀማል፡ በእያንዳንዱ ጊዜ ሁለት ኮሮችን የመፈጸሚያ-ግለፀታ ቁጥሮችን ብቻ ተነባ ለቆቅ ሊሆን ያለባን ይምረጣል፣ አጠቃላይ ጨዋ አያስፈልግም፣ ሁሉንም ኮሮች የአቶሚክ ለምድርም አያስፈልግም። `CoreLoadTable` ቁጥሪዎች እያንዳንዱ በራሱ ይጠበቃል፣ የምርጫ ውጤት ቦታ-ምክረ-ቃይ ብቻ ሲሆን ምክንያት-ነጥብ አይደለም፤ ትክክለኛነት `OwnedConnGuard` ያረጋግጣል፣ ወረቀት-ጤመነት፣ መጠፋት እና መዝጋት በማሳጠጥ ከተፈረሰ በትክክል አንድ ጊዜ ባህሪ ይመልሳል። የምረጫ ሁኔታ ከፖርቱ ጋር በኮሩ ይቀመጣል፣ `PowerOfTwo` እና `RoundRobin` ቋሚ-ጊዜ ናቸው፣ `LeastLoaded` መስመራዊ ማፈልግ ነው።
