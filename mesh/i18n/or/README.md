# hio_mesh

hio ରନ୍ତାଇମର କ୍ରସ୍-କୋର୍ କମ୍ୟୁନିକେସନ୍ ସ୍ତର, ଶେୟର୍ଡ-ମେମୋରୀ ମଲ୍ଟି-କୋର୍ ଏବଂ ଥ୍ରେଡ୍-ବାଉଣ୍ଡ ରନ୍ତାଇମ ପାଇଁ। ଏହା ପ୍ରତ୍ୟେକ କୋର୍ ଯୁଗଳ ପାଇଁ ଏକ ଦିଗାବସ୍ତ SPSC ଚାନେଲ୍ ଧରି ରଖେ, ପ୍ରତ୍ୟେକ କୋର୍ ପାଇଁ ବାହାର ପ୍ରୋଡ୍ୟୁସରଙ୍କ ସମାନ୍ତରାଳ ଲେଖନୀୟ ଇନ୍ବକ୍ସ ଧରି ରଖେ, ଏବଂ ସ୍ଲିପ୍-ଏଜ୍ ଦ୍ୱାରା କ୍ରସ୍-କୋର୍ ୱେକଅପ୍ ସମନ୍ୱୟ କରେ।

ଚ୍ୟାନେଲ୍ ଓ ଇନ୍‌ବକ୍ସ ଉପରେ ତିନୋଟି ଉପସିଷ୍ଟମ୍ ଯୋଗାଯାଏ: `SockDispatcher` ଲିସେନ୍ ପକ୍ଷରେ ମିଳିଥିବା ଅବନ୍ଧିତ ସକେଟ୍‌ଗୁଡ଼ିକୁ ଲୋଡ୍ ଅନୁଯାୟୀ ବିଭିନ୍ନ କୋର୍‌ରେ ବଣ୍ଟେ; `SpawnHub` କୋର୍ ଅନୁସାରେ ଇନ୍‌ବକ୍ସ ସୃଷ୍ଟି କରି ସେଗୁଡ଼ିକୁ worker ଓ client ଭାବେ ବିଭକ୍ତ କରେ, `SpawnClient::spawn_on` `!Send` futureକୁ ନିର୍ଦ୍ଦିଷ୍ଟ କୋର୍‌ରେ ନିଷ୍ପାଦନ ପାଇଁ ପଠାଏ; `Sharded<T>` ପ୍ରତ୍ୟେକ କୋର୍ ପାଇଁ ସ୍ୱତନ୍ତ୍ର ଥ୍ରେଡ୍‌ରେ ଏକ `!Send` ସେବା ଇନ୍‌ଷ୍ଟାନ୍ସ ରଖେ ଏବଂ କୋର୍-ଅନ୍ତର୍ଗତ କଲ୍ ପାଇଁ ପ୍ରବେଶବିନ୍ଦୁ ଯୋଗାଏ। `Sharded` ପ୍ରତ୍ୟେକ ଶାର୍ଡ୍‌ର ଭିତରୁ ଥିବା `SpawnInbox` ଓ ୱେକ୍ ସ୍ଲଟ୍ `WakeSlot`କୁ ସିଧାସଳଖ ବ୍ୟବହାର କରେ, `SpawnHub` କିମ୍ବା `WakeMatrix` ମାଧ୍ୟମରେ ନୁହେଁ। ଏହି ପଥଗୁଡ଼ିକ କେବଳ ମାଲିକାନା ସ୍ଥାନାନ୍ତର କରନ୍ତି, କାର୍ଯ୍ୟର ଅବସ୍ଥାକୁ ସେୟାର କରନ୍ତି ନାହିଁ।

## ମୂଳ ବୈଶିଷ୍ଟ୍ୟ

- ନିସ୍ୱଳ-ଆଲୋକେସନ୍ ଦିଗ୍ମୁଖୀକୃତ SPSC ମାଟ୍ରିକ୍ସ: `MeshSpscMatrix::new(core_cnt, ring_cap)` କେବଳ `core_cnt²` ଟି `CachePad<LazySpscRing<T>>` ହେଡର ଆଲୋକେଟ୍ କରେ, ସ୍ଲଟ୍ ଆରେ ପ୍ରଥମ ଲେଖା ସମୟରେ ହିଁ ଆଲୋକେଟ୍ ହୁଏ। ସଂଚାର-ରାହଯାଉନଥିବା ଦିଗ୍ମୁଖୀକୃତ ଯୁଗଳ ଓ ଅବ୍ୟବହୃତ କର୍ଣ୍ଣ ରେଖା ସ୍ଲଟ୍ ମେମୋରୀ ଦଖଳ କରେ ନାହିଁ। `CachePad` x86_64 ଓ aarch64 ରେ 128 ବାଇଟ୍-ସମାନ୍ତର ଅବସ୍ଥାରେ ଅଛି, ପାଡ଼ାସୀ ଦିଗ୍ମୁଖୀକୃତ ଯୁଗଳ ପରସ୍ପର ସହ କ୍ୟାଶ୍ ଲାଇନ୍ ପାଇଁ ପ୍ରତିଯୋଗିତା କରେ ନାହିଁ। ମାଟ୍ରିକ୍ସଟି `!Sync`, `split` ପ୍ରତ୍ୟେକ କୋର୍ ପାଇଁ ଅନନ୍ୟ `CoreEndpoint` ବାହାର କରେ; ଏଣ୍ଡପଏଣ୍ଟଟି `Send` କିନ୍ତୁ `!Sync`, ଯାହା ନିଶ୍ଚିତ କରେ ଯେ ପ୍ରତ୍ୟେକ ରିଙ୍ଗରେ କେବଳ ଗୋଟିଏ ଉତ୍ପାଦକ ଥ୍ରେଡ୍ ଓ ଗୋଟିଏ ଉପଭୋକ୍ତା ଥ୍ରେଡ୍ ଅଛି।
- ବିଭକ୍ତ, ବିନା-ବକ୍ସ MPSC ଇନ୍‌ବକ୍ସ: `MpscInbox<T>` ମୂଲ୍ୟଗୁଡ଼ିକୁ ସିଧାସଳଖ `hio_queue::MpscSeg<T>`ରେ ସଂରକ୍ଷଣ କରେ; ପ୍ରଥମେ କ୍ୟୁରେ ପ୍ରବେଶ କରିବା ପୂର୍ବରୁ କୌଣସି ଆଲୋକନ କରେ ନାହିଁ, ସ୍ଥିର ଟ୍ରାଫିକ୍‌ରେ 64ଟି ସ୍ଲଟ୍‌ର ବ୍ଲକ୍‌କୁ ପୁନଃବ୍ୟବହାର କରି ଦୁଇଟି ବ୍ୟାକ୍‌ଅପ୍ ବ୍ଲକ୍ ରଖାଯାଏ, ଏବଂ ପ୍ରତ୍ୟେକ ସନ୍ଦେଶ ପାଇଁ ଆଉ ବକ୍ସିଂ କରାଯାଏ ନାହିଁ। କ୍ୟୁରେ ପ୍ରବେଶ କରିବାବେଳେ ପ୍ରଥମେ `pending_cnt.fetch_add(1, Release)` କରାଯାଏ, ତା'ପରେ ମୂଲ୍ୟ ଲେଖାଯାଏ; ନିଦର ସୀମାରେ ପୁନଃଯାଞ୍ଚ କଲେ ମଧ୍ୟ ପ୍ରକାଶିତ ହେଉଥିବା ଏଲିମେଣ୍ଟ ଛୁଟିଯାଏ ନାହିଁ; `try_pop` ମୂଲ୍ୟ ନେବା ପରେ `fetch_sub(1, Release)` କରେ, ଆଗରୁ ସ୍ଥାନ ଧାରଣ କରିଥିବା କିନ୍ତୁ ପ୍ରକାଶିତ ହୋଇନଥିବା ଏଲିମେଣ୍ଟ ମିଳିଲେ ଖାଲି ଚକ୍ର କରିବା ପରିବର୍ତ୍ତେ ପଛକୁ ହଟିଯାଏ, `trim_spare` ବ୍ୟାକ୍‌ଅପ୍ ବ୍ଲକ୍‌ଗୁଡ଼ିକୁ ଫେରାଇପାରେ। ପ୍ରଡ୍ୟୁସର୍ ହ୍ୟାଣ୍ଡଲ୍ `MpscPush<'_, T>` ଓ `InboxTx<T>` `Sync` ଲାଗୁ କରି ଅନେକ ପ୍ରଡ୍ୟୁସର୍‌କୁ ସେୟାର୍ଡ ଲେଖା ସମର୍ଥନ କରନ୍ତି, `InboxRx<T>` ଓ `MpscInbox` ଏକ-ବାଇଟ୍ ଲକ୍‌ହୀନ ୱେକ୍ ସ୍ଲଟ୍ `InboxWaker` ମାଧ୍ୟମରେ ଜିରୋ-ପୋଲିଂ `recv_async` ଓ `drain_async` ଯୋଗାଏ।
- ସ୍ଲିପ୍-ଏଜ୍ ୱେକଅପ୍: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` — ଏହି ଚାରୋଟି ଅବସ୍ଥା ଦ୍ୱାରା ଦୁଇ ପାର୍ଶ୍ୱକୁ ସମନ୍ୱୟ କରେ, ଅବସ୍ଥା-ଯନ୍ତ୍ର `hio_queue::SleepGate` ପୁନର୍ବିନୟୋଗ କରେ, ଏକ୍ସିକ୍ୟୁଟର ଏବଂ ଅନ୍ୟ hio ଉପାଦାନଗୁଡ଼ିକ ସହିତ ଗୋଟିଏ ସମାନ Dekker-ଏଜ୍ ବନ୍ଧନ କରେ। ପ୍ରୋଡ୍ୟୁସର ପ୍ରଥମେ ସନ୍ଦେଶ ପ୍ରକାଶ କରେ, `light_barrier` ପରେ ଅବସ୍ଥା ପଢ଼େ; କେବଳ `CORE_SLEEPING -> CORE_PENDING` ଏହି ସଂଘୀର୍ଣ୍ଣ ଏଜ୍ ମାତ୍ର `RemoteWake` ଦ୍ୱାରା କର୍ଣେଲ୍ ଭିତରକୁ ଯାଏ, ବ୍ୟାକ୍‌ଏଣ୍ଡ୍ ଗ୍ରହଣ କରିବା ପରେ ହିଁ `CORE_NOTIFIED` ସେଟ୍ ହୁଏ। `CORE_PENDING` ସହ ଟକ୍କର ହୋଇଥିବା ପ୍ରୋଡ୍ୟୁସର ଏହି କ୍ଲେମ୍ ସ୍ଥିର ହେବା ପର୍ଯ୍ୟନ୍ତ ଅପେକ୍ଷା କରେ, ପହଞ୍ଚିନଥା'କିଛି କ୍ଲେମ୍‌କୁ ନୋଟିଫାଇଡ୍ ଭାବେ ଧରିବ ନାହିଁ; ୱେକଅପ୍ ବିଫଳ ହେଲେ ଏଜ୍‌କୁ `CORE_SLEEPING` କୁ ପଶାପାଶିଆଯାଏ, ପରবର୍ତ୍ତୀ ପ୍ରୋଡ୍ୟୁସର (କିମ୍ବା କଲ୍‌ସାଇଡ୍ ରିଟ୍ରାଇ) ନୂତନପରି ୱେକଅପ୍ ଆରମ୍ଭ କରେ। କନ୍ସ୍ୟୁମର `prepare_sleep` ପ୍ରଥମେ ସ୍ଲିପ୍-ସ୍ଟେଟ୍‌ରେ ପ୍ରବେଶ କରେ (ଏହି କାର୍ଯ୍ୟ ନିଜେ ପୂର୍ଣ୍ଣ-ପ୍ରକ୍ରିୟା ଲେଖ-ବାଫର୍ ଫ୍ଲସ୍ ଧରିଥାଏ), ପରେ କ୍ୟୁକୁ ରି-ଚେକ୍ କରେ, ନିଃସନ୍ଦେହ ନିର୍ଜନ କାମ ନଥା'ଲେ ହିଁ ସସ୍ପେଣ୍ଡ ଅନୁମତି ମିଳେ; ସସ୍ପେଣ୍ଡ ରିଟର୍ନ୍ ପରେ `finish_sleep` ଚାଳିତ ହୁଏ। `WakeMatrix<R>` ପ୍ରତ୍ୟେକ କୋର୍ ପାଇଁ ଏକ ସ୍ୱାଧୀନ କାଶ୍-ଲାଇନ୍-ଆଲାଇନ୍ଡ୍ ଗେଟ୍ ରଖେ, `new` ଦ୍ୱାରା ସ୍ୱାଧୀନ ଅବସ୍ଥା ତିଆରି କରିପାରିବ, `new_with_state` ଦ୍ୱାରା ଏକ୍ସିକ୍ୟୁଟରର `CoreState` ସହ ସେୟାର୍ କରିପାରିବ।
- ଦୂରସ୍ଥ `!Send` future ନିଷ୍ପାଦନ: `SpawnClient::spawn_on`ର ସୀମାବଦ୍ଧତା ହେଉଛି `F: AsyncFnOnce() -> T + Send + 'static` ଓ `T: Send + 'static`। କ୍ଲୋଜର୍‌ର ପରିବେଶ ଓ ଆଉଟପୁଟ୍‌କୁ ଥ୍ରେଡ୍‌-ଅନ୍ତର୍ଗତ ଭାବେ ସ୍ଥାନାନ୍ତର କରିବାକୁ ପଡ଼େ, କିନ୍ତୁ ଲକ୍ଷ୍ୟ କୋର୍‌ରେ କ୍ଲୋଜର୍‌ରୁ ନିର୍ମିତ future `!Send` ହୋଇପାରେ, ଏବଂ `Rc`, `Cell`, `RefCell` ଧାରଣ କରିପାରେ। ଲକ୍ଷ୍ୟ କୋର୍‌ରେ ଥ୍ରେଡ୍ `CoreContext`ରେ ପ୍ରବେଶ କରିବା ପରେ କ୍ଲୋଜର୍‌କୁ ନିଷ୍ପାଦନ କରାଯାଏ, ଏବଂ `try_spawn_local` ଦ୍ୱାରା futureକୁ ସ୍କେଡ୍ୟୁଲ୍ କରାଯାଏ; panicକୁ ଧରି `MeshError::TaskPanicked`ରେ ପରିଣତ କରାଯାଏ। ଫଳାଫଳ `RemoteJoinHandle<T>` ମାଧ୍ୟମରେ ଫେରାଯାଏ; ଏହି ହ୍ୟାଣ୍ଡଲ୍ `hio_queue::Oneshot`ର ଲକ୍‌ହୀନ ଏକକ-ମୂଲ୍ୟ ଚ୍ୟାନେଲ୍‌ ଉପରେ ଆଧାରିତ। ଲକ୍ଷ୍ୟ କୋର୍ ଫଳାଫଳ ପ୍ରକାଶ କରିବାବେଳେ କୌଣସି ଲକ୍ କରେ ନାହିଁ, ତେଣୁ ମୂଳ କୋର୍, ତୃତୀୟ କୋର୍ କିମ୍ବା ବାହ୍ୟ ଏକ୍ସିକ୍ୟୁଟର୍‌ରୁ ଅପେକ୍ଷା କରାଯାଇପାରେ; ହ୍ୟାଣ୍ଡଲ୍‌କୁ ଫିଙ୍ଗିଦେଲେ କେବଳ ଅପେକ୍ଷା ବନ୍ଦ ହୁଏ, କାର୍ଯ୍ୟକୁ ବାତିଲ କରାଯାଏ ନାହିଁ। କାର୍ଯ୍ୟ ପ୍ରଥମେ କ୍ୟୁରେ ପଡ଼େ, ତା'ପରେ ୱେକ୍ କରାଯାଏ; ତେଣୁ `spawn_on` `(RemoteJoinHandle<T>, Result<()>)` ଫେରାଏ: ବାହ୍ୟ ଭାଗ କେବଳ ଅକ୍ୟୁଇଡ୍ ହେଉଥିବା କାର୍ଯ୍ୟ ସୂଚାଏ, ଭିତର ଭାଗ କ୍ୟୁରେ ପଡ଼ିସାରିଥିବା କାର୍ଯ୍ୟର ୱେକ୍ ଫଳାଫଳ ଜଣାଏ। ୱେକ୍ ବିଫଳ ହେଲେ `MeshError::WakeFailed` ଫେରାଯାଏ; କାର୍ଯ୍ୟ ଏବେ ମଧ୍ୟ ଇନ୍‌ବକ୍ସରେ ଥାଏ, ହ୍ୟାଣ୍ଡଲ୍ ବୈଧ ରହେ। କଲର୍ `SpawnClient::notify` ଦ୍ୱାରା ପୁନଃ ୱେକ୍ ପ୍ରୟାସ କରିବା ପରେ ସାଧାରଣ ଭାବେ ହ୍ୟାଣ୍ଡଲ୍‌କୁ await କରି ଫଳାଫଳ ପାଏ; ପୁନଃ ପଠାଇବା ଆବଶ୍ୟକ ନାହିଁ, ଓ ଫଳାଫଳ ହରାଇବାର ମଧ୍ୟ ସମ୍ଭାବନା ନାହିଁ।
- ସମମିତ ଶାର୍ଡିଂ କଣ୍ଟେନର୍: `Sharded<T>` ପ୍ରତ୍ୟେକ କୋର୍ ପାଇଁ ସ୍ୱତନ୍ତ୍ର ଥ୍ରେଡ୍‌ରେ ଏକ `!Send` ସେବା ଇନ୍‌ଷ୍ଟାନ୍ସ ନିର୍ମାଣ କରେ; `invoke_on` / `invoke_on_all` / `map_reduce` କୋର୍-ଅନ୍ତର୍ଗତ କଲ୍ କରି ଫଳାଫଳକୁ ଏକତ୍ର କରେ, ଏବଂ `stop` ପ୍ରଥମେ କାର୍ଯ୍ୟଗୁଡ଼ିକୁ ଖାଲି କରି ତା'ପରେ ଗୋଟିଏ ପରେ ଗୋଟିଏ ପୁନଃପ୍ରାପ୍ତ କରେ। `invoke_on` କେବଳ ଥରେ ୱେକ୍ ପଠାଏ: କାର୍ଯ୍ୟ ସେହି ଶାର୍ଡ୍‌ର `SpawnInbox`ରେ ଲେଖାଯିବା ପରେ, ଶାର୍ଡ୍‌ର ନିଜ ରୁଟ୍ ୱେକର୍ ଲକ୍ଷ୍ୟ Futureକୁ ଏକାସାଙ୍ଗେ ଚିହ୍ନଟ କରି ଲୁପ୍‌କୁ ୱେକ୍ କରେ; ଶାର୍ଡ୍ ଲୁପ୍ ଓ ଷ୍ଟପ୍ ସିଗ୍ନାଲ୍ ଏକାଟିଏ ଭିତର ଲକ୍‌ହୀନ ୱେକ୍ ସ୍ଲଟ୍ `WakeSlot` ସେୟାର୍ କରେ। ପୁରୁଣା ୱେକର୍‌କୁ ପ୍ରତିସ୍ଥାପନ କରିବାବେଳେ କେବଳ ପୁରୁଣା ବକ୍ସକୁ ଅବସରପ୍ରାପ୍ତ ଲିଙ୍କ୍‌ଲିଷ୍ଟରେ ଲଗାଯାଏ, ସ୍ଲଟ୍‌ର ଡିଷ୍ଟ୍ରକ୍ସନ୍ ହେବା ପରେ ମୁକ୍ତ କରାଯାଏ। ଷ୍ଟାର୍ଟପ୍ ପ୍ରବେଶବିନ୍ଦୁ ତିନି ସ୍ତରର: `start_with` ଏକକ ପାରାମିଟର୍‌ରେ ଷ୍ଟାର୍ଟ କରେ, `start_with_arg` ପ୍ରତ୍ୟେକ କୋର୍ ପାଇଁ ପାରାମିଟର୍ ଗ୍ରହଣ କରେ, `start_with_enter` ଡ୍ରାଇଭର୍ ସ୍ଥାପିତ ହେବା ପରେ କାର୍ଯ୍ୟ ଥ୍ରେଡ୍‌ର ଜୀବନକାଳ ପର୍ଯ୍ୟନ୍ତ ରହୁଥିବା ଏକ ଏଣ୍ଟ୍ରି ଗାର୍ଡ ସ୍ଥାପନ କରେ ଯାହା `init` ଓ ସମସ୍ତ କଲ୍‌କୁ ଓଭରରାଇଟ୍ କରେ; `start_with_enter_tick` ଶାର୍ଡ୍ ଏକ୍ସିକ୍ୟୁଟର୍‌କୁ କଲର୍‌ର ରନ୍‌ଟାଇମ୍ ଟାଇମର୍ ସ୍କେଲ୍ ଅନୁସରଣ କରିବାକୁ ଦେଇଥାଏ। `core_cnt`, `stop` ଓ `stop_blocking` ଯଥାକ୍ରମେ ଶାର୍ଡ୍ ସଂଖ୍ୟା, ଆସିଙ୍କ୍ରୋନସ୍ ଷ୍ଟପ୍ ଓ ସିଙ୍କ୍ରୋନସ୍ ଷ୍ଟପ୍ ପାଇଁ ପଚାରିପାରେ।
- ସକେଟ୍ ବିତରଣ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` କୋର୍ ସଂଖ୍ୟା, ରିଙ୍ଗ୍ କ୍ଷମତା, ୱେକ୍ ମ୍ୟାଟ୍ରିକ୍ସ ଏବଂ ଚୟନ ନୀତିକୁ ସ୍ଥିର କରେ; `split` ପ୍ରତ୍ୟେକ କୋର୍ ପାଇଁ ଗୋଟିଏ `SockCorePort`, ସେୟାର୍ `Arc<CoreLoadTable>` ଏବଂ `Arc<WakeMatrix<R>>` ଦିଏ। `CoreLoadTable` ପ୍ରତ୍ୟେକ କୋର୍ ପାଇଁ ଗୋଟିଏ କ୍ୟାସ୍-ଲାଇନ୍-ଆଲାଇନ୍ `AtomicU32` ରଖେ; `SelectPolicy::PowerOfTwo` କେବଳ ଦୁଇଟି ରିଲାକ୍ସଡ୍ ପଠନ କରି ସ୍ଥିର ସମୟରେ ଲକ୍ଷ୍ୟ ଚୟନ କରେ, `RoundRobin` ପୋର୍ଟ-ନିଜସ୍ୱ କର୍ସର୍ ବ୍ୟବହାର କରେ, `LeastLoaded` ରେଖୀୟ ସ୍କାନ୍ କରେ; ରାଣ୍ଡମ୍ ସ୍ରୋତ `fastrand::Rng`, ବୀଜ କଲର୍ ଦ୍ୱାରା ଦିଆଯାଏ। ପ୍ରତ୍ୟେକ ବିତରଣରେ ପ୍ରଥମେ `OwnedConnGuard::acquire` ଦ୍ୱାରା ଲକ୍ଷ୍ୟ ଲୋଡ୍ ସ୍ଲଟ୍ ଅକ୍ତିଆର କରାଯାଏ; ରିଙ୍ଗ୍ ପୂର୍ଣ୍ଣ, ବାତିଲ୍ କିମ୍ବା ବନ୍ଦ ହେଲେ ଏନଭେଲପ୍ ବିନାଶ ସହିତ ସ୍ୱୟଂଚାଳିତ ଭାବେ ରୋଲବ୍ୟାକ୍ ହୁଏ। ଲକ୍ଷ୍ୟ କୋର୍ `try_recv_from` କିମ୍ବା `drain_inbox` ମାଧ୍ୟମରେ `AdoptedSock<S>` ପାଏ; ସକେଟ୍ ସକ୍ରିୟ ଥିବା ପର୍ଯ୍ୟନ୍ତ ଲୋଡ୍ ଗଣନା ରହେ, ଗାର୍ଡ ଛଡ଼ାଗଲେ ସେହି କୋର୍ର ଗଣନା ଏକକ କମିଯାଏ ଏବଂ ଅନ୍ୟ ସଂଯୋଗ ନ ଥିଲେ ଶୂନ୍ୟ ହୋଇଯାଏ। `dispatch_to` ସିଧାସଳଖ ନିର୍ଦ୍ଦିଷ୍ଟ କୋର୍କୁ ପ୍ରେରଣ କରେ, `try_recv_envelope_from` ଗାର୍ଡ ସହିତ `SockEnvelope<S>` ଫେରାଇ ଆଣେ; `new_from_remote_li` ପ୍ରତ୍ୟେକ କୋର୍ର ୱେକ୍ ହ୍ୟାଣ୍ଡେଲ୍ ବ୍ୟବହାର କରି ସିଧାସଳଖ ଡିସ୍ପାଚର୍ ତିଆରି କରେ, `load_table` / `wake_gate` / `has_pending` କାର୍ଯ୍ୟକାରୀ ଥ୍ରେଡ୍ ପ୍ରଶ୍ନ ପାଇଁ ଉପଲବ୍ଧ।

## ଫାଇଲ୍ ବ୍ୟବସ୍ଥା

- `src/lib.rs`: ମୋଡ୍ୟୁଲ୍ ଘୋଷଣା, କ୍ରେଟ୍ ମୂଳ ପୁନଃ-ରପୋର୍ଟ, କ୍ରେଟ୍-ସ୍ତରୀୟ ଡକ୍ୟୁମେଣ୍ଟେସନ୍ ଓ ସମସ୍ତ-ସ୍ତରୀୟ ଲିଣ୍ଟ ସଂକଳ୍ପ।
- `src/error.rs`: `MeshError` ର ପ୍ରତ୍ୟେକ ବିଫଳ ଶାଖା ଓ `Result<T>` ଅଲିଆସ୍।
- `src/spsc.rs`: `MeshSpscMatrix` ଓ ପ୍ରତ୍ୟେକ-କୋର୍ ଏଣ୍ଡପଏଣ୍ଟ `CoreEndpoint`।
- `src/mpsc.rs`: `MpscInbox` ଓ ଉତ୍ପାଦକ ହ୍ୟାଣ୍ଡଲ୍ `MpscPush`।
- `src/wake.rs`: `CoreWakeGate` ଚତୁର୍-ଅବସ୍ଥା ଏଜ୍ ଓ `WakeMatrix`।
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` ଏବଂ `hio_queue::Oneshot` ଉପରେ ଗଠିତ `RemoteJoinHandle`।
- `src/sharded/`：`Sharded<T>` ଏକ ସମମିତ ଶାର୍ଡେଡ୍ କଣ୍ଟେନର, ଯେଉଁଥିରେ ପ୍ରତ୍ୟେକ ଶାର୍ଡର ଇନବକ୍ସ, ୱେକ୍ ସ୍ଲଟ୍, ଷ୍ଟାର୍ଟଅପ୍ ହ୍ୟାଣ୍ଡସେକ୍, ଷ୍ଟପ୍ ସିଗ୍ନାଲ୍ ଏବଂ ୱାର୍କର୍ ଥ୍ରେଡ୍ ଜୀବନଚକ୍ର ରହିଛି; ୱାର୍କର୍ ଥ୍ରେଡ୍ ଷ୍ଟାକ୍‌ର ନିମ୍ନସୀମା ରନଟାଇମ୍ ସହିତ ସମାନ।
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ଓ `SelectPolicy`।
- `examples/spawn_dispatch.rs`: `!Send` future ର ଦୂର-ନିର୍ବାହ ଓ କୋର୍-ଆଧାରିତ ସକେଟ୍ ଡିସ୍ପାଟ୍ଚର ସମ୍ପୂର୍ଣ୍ଣ ଦେଖାଦେଖି।

## ପ୍ରୟୋଗ ଓ ଇଣ୍ଟରଫେସ୍

ନିମ୍ନରେ ଦିଆଯାଇଥିବା ସମ୍ପୂର୍ଣ୍ଣ ଚାଳନୀୟ ଉଦାହରଣ `examples/spawn_dispatch.rs` ସହ ସମ୍ବନ୍ଧିତ:

```rust
//! ଓର୍କ-କୋର୍ ଉପରେ `!Send` future ଚାଳନା, ଏବଂ mେsh ର ବିଭିନ୍ନ କୋର୍ ମଧ୍ୟରେ ସକେଟ୍ ଡିସ୍ପାଚ।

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

/// ଦୂରବର୍ତ୍ତୀ ସ୍ପାଉନ୍‌ଗୃତ୍ ଓର୍କ-କୋର୍ ଗ୍ରହଣ କରେ।
const SPAWN_CORE: usize = 0;

/// ଡିସ୍ପାଚରକୁ ସ୍ୱପନନ୍ତ ସକେଟ୍ ସଂଖ୍ୟା।
const CONN_CNT: usize = 16;

/// ଡିସ୍ପାଚରର ଅବମୁଖ୍ୟ କୋର୍ ସଂଖ୍ୟା।
const CORE_CNT: usize = 3;

/// ରିଂ କ୍ୟାପାସିଟି: ପ୍ରତ୍ୟେକ ଡିସ୍ପାଚ୍ଡ୍ ସକେଟ୍ ଗଠାଯିବ, କ୍ୟୁୟୁ-ପୂର୍ଣ୍ଣ ହେଲେ ରାଇଲବ୍ ହବ ନାହିଁ।
const RING_CAP: usize = CONN_CNT;

/// ପ୍ରତ୍ୟେକ ରଣ୍ଡ୍‌ରେ ଓର୍କ-ଥ୍ରେଡ୍ ସଂଚାଳିତ ଜୋବ୍ ଓ ଟାସ୍କ ବଜେଟ୍।
const BUDGET: usize = 32;

/// ରେଖୀୟ ସକେଟ୍ ସିମ୍ୟୁଲେସନ୍: `Copy` ନୁହେ'ନି, ତେଣୁ ଡିସ୍ପାଚ ସମୟରେ ପ୍ରକୃତ ଡେସ୍କରିପ୍ଟର୍ ଭଳି ମୋଭ୍ ହୁଏ।
struct MockUnboundSock {
  /// ଫାଇଲ୍-ଡେସ୍କରିପ୍ଟରର ସ୍ଥାନାନ୍ତର ଅଭିନ୍ନ ପରିଚୟ।
  fd_id: usize,
}

/// ସକେଟ୍-ଆଇଡିରୁ ନିର୍ଗତ ନିର୍ଣ୍ଣୟକ ପିଅର-ଆଡ୍ରେସ୍।
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// ଅବସିମିତିକ ଚାନେଲ୍ ଦ୍ୱାରା ସମ୍ପୂର୍ଣ୍ଣ ୱେକ୍-ହ୍ୟାଣ୍ଡଲ୍।
///
/// ସ୍ଲିପ୍-ରିଚେକ୍ ଓ ସସ୍ପେଣ୍ଡ ମଧ୍ୟରେ ପଠାଯାଇଥିବା ୱେକଅପ୍ କ୍ୟୁୟୁରେ ରହିଯାଏ, ତେଣୁ
/// ଓର୍କ-ଥ୍ରେଡ୍ ପୂର୍ବରୁ ଘଟିଥିବା ନୋଟିଫିକେସନ୍ ଉପରେ ବ୍ଲକ୍ ହବ ନାହିଁ।
#[derive(Clone)]
struct ParkWake {
  /// ସସ୍ପେଣ୍ଡ ଅବସ୍ଥାରେ ଥିବା ଓର୍କ-ଥ୍ରେଡ୍ ଉଠାଏ।
  tx: Sender<()>,
}

impl ParkWake {
  /// ଓର୍କ-ଥ୍ରେଡ୍ ଧରିଥିବା ରିସିଭର ଓ ସମ୍ପର୍କିତ ହ୍ୟାଣ୍ଡଲ୍ ସୃଷ୍ଟି କରେ।
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// କେବେ ସସ୍ପେଣ୍ଡ ହେବନଥିବା କୋର୍ ପାଇଁ ହ୍ୟାଣ୍ଡଲ୍ ସୃଷ୍ଟି କରେ।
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

/// ଅପେକ୍ଷା ଥ୍ରେଡ୍-ସସ୍ପେନ୍ସ୍ ଭାଙ୍ଗିବା ପାଇଁ ଲୋକାଲ୍ ଟାସ୍କ ୱେକର।
struct ThreadWake {
  /// `block_on` ଉପରେ ବ୍ଲକ୍ ଥିବା ଥ୍ରେଡ୍।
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

/// କଲର-ଥ୍ରେଡ୍ ଉପରେ `fut` କୁ ସମ୍ପୂର୍ଣ୍ଣତା ପର୍ଯ୍ୟନ୍ତ ଚାଳନା କରେ।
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

/// ଏକକ କୋର୍ ପାଇଁ ସ୍ପାଉନ୍‌ଗୃତ୍ ଜୋବ୍ ଓ ଲୋକାଲ୍ ଟାସ୍କ ଖାଲି କରେ, `stop` ସେଟ୍ ହେବା ପର୍ଯ୍ୟନ୍ତ।
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ପ୍ରଥମେ କ୍ୟୁୟୁରେ ଥିବା ଜୋବ୍ ଚାଳନା କରେ, ପରେ ସ୍ଲିପ୍-ଗେଟ୍‌ର ଫୁଲ-ବ୍ୟାରିଅର୍ ତଳେ
    // ଇନ୍ବକ୍ସ ଓ ଲୋକାଲ୍ କ୍ୟୁୟୁକୁ ରି-ଚେକ୍ କରେ, ତା'ପରେ ହିଁ ସସ୍ପେଣ୍ଡ ଅନୁମତି ଦିଏ।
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

/// `SPAWN_CORE` ଉପରେ `!Send` future ଚାଳନା କରି ଫଳାଫଳର ଅପେକ୍ଷା କରେ।
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // ଆଭ୍ୟନ୍ତରୀଣ ଫଳାଫଳ ପୂର୍ବରୁ କ୍ୱିୟୁରେ ରଖାଯାଇଥିବା କାର୍ଯ୍ୟର ୱେକ୍ ଫଳାଫଳ ରିପୋର୍ଟ କରେ; ଯଦି ୱେକ୍ ପୁନଃଚେଷ୍ଟା ଆବଶ୍ୟକ ହୁଏ, ତଥାପି ହ୍ୟାଣ୍ଡେଲ୍ ବୈଧ ରହେ।
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // ଦୁଇଟି `Rc<Cell>` ଲୋକାଲ୍ ଭେରିଏବଲ୍ future କୁ `!Send` କରିଦିଏ; ଉଭୟ କେବଳ
      // ଓର୍କ-କୋର୍ ଉପରେ ସୃଷ୍ଟି ଓ ବ୍ୟବହାର, କେବେ ମଧ୍ୟ କଲର-ଥ୍ରେଡ୍ ଉପରେ ନାହିଁ।
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // ସସ୍ପେଣ୍ଡ ଅବସ୍ଥାର ଓର୍କ-ଥ୍ରେଡ୍ ଫ୍ରୀ କରେ, ଥା' ଚକ୍ରଟି ଷ୍ଟପ୍-ଫ୍ଲାଗ୍ ଦେଖିପାରିବ।
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// ଦ୍ୱିତୀୟ-ମାଧ୍ୟମ ରେଣ୍ଡମ୍ ସିଲେକ୍ସନ୍ ଦ୍ୱାରା ସିମୁଲେଟେଡ୍ ସକେଟ୍ ଡିସ୍ପାଚ କରି ଲୋଡ୍-ମୁକ୍ତି ପରୀକ୍ଷା କରେ।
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

  // କୋର୍ 0 ଅଭିଗ୍ରାହି ଭୂମିକାରେ: ପ୍ରତ୍ୟେକ ସକେଟ୍ ଦ୍ୱିତୀୟ-ମାଧ୍ୟମ ରେଣ୍ଡମ୍
  // ପ୍ରିଟିକ୍ସି ଦ୍ୱାରା ବାଛିନିଆଯାଏ, ଲକ୍ଷ୍ୟ କୋର୍‌ର ଦିଗାବସ୍ତ ରିଂ ଦ୍ୱାରା ଗତି କରେ।
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // ପ୍ରତ୍ୟେକ ପୋର୍ଟ ନିଜ କୋର୍ ଆଡ଼କୁ ପଠାଯାଇଥିବା ସକେଟ୍ ଖାଲି କରେ।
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

  // ଗ୍ରାହ୍ଣ କରିଥିବା ସକେଟ୍ ତ୍ୟାଗ ସମସ୍ତ ଗାର୍ଡ୍ ଫ୍ରୀ କରେ, ଲୋଡ୍-ଟେବଲ୍ ଶୂନ୍ୟ କରେ।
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

## ଡିଜାଇନ୍ ପୃଷ୍ଠଭୂମି

କ୍ରସ୍-କୋର୍ କମ୍ୟୁନିକେସନ୍‌ରେ ଦୁଇଟି ପ୍ରଚଳିତ ପଦ୍ଧତି ଅଛି: ଗୋଟିଏ ଗ୍ଲୋବାଲ୍ କ୍ୟୁୟୁ ସେୟାର୍ କରିବା, କିମ୍ବା ପ୍ରତ୍ୟେକ କୋର୍ ଯୁଗଳ ପାଇଁ ସ୍ୱାଧୀନ ଚାନେଲ୍ ସ୍ଥାପନ କରିବା। ଗ୍ଲୋବାଲ୍ କ୍ୟୁୟୁକୁ ଗ୍ଲୋବାଲ୍ ସିଙ୍କ୍ରେନାଇଜେସନ୍ ଦରକାର, କୋର୍ ଯେତେ ଅଧିକ ଥିବ କମ୍ପିଟେସନ୍ ସେତେ ଅଧିକ; ସ୍ୱାଧୀନ ଚାନେଲ୍ କମ୍ପିଟେସନ୍କୁ ଗୋଟିଏ କୋର୍ ଯୁଗଳ ମଧ୍ୟରେ ସୀମିତ କରେ, କିନ୍ତୁ `core_cnt²` ଟି ରିଂର ସ୍ଲଟ୍-ମେମୋରୀ ପ୍ରକୃତ କମ୍ୟୁନିକେସନ୍-ଭୂମିକାଞ୍ଚେକ ଅଧିକ ହୋଇପାରେ। `hio_mesh` ସ୍ୱାଧୀନ ଚାନେଲ୍‌ର ଲକ୍-ମୁକ୍ତ ଗୁଣ ରଖିଥାଏ, ସମସ୍ତେ ସ୍ଲଟ୍ ବୀଣୀକରଣକୁ ପ୍ରଥମ ଲେଖା ପର୍ଯ୍ୟନ୍ତ ଅନୁସଂଚାଳିତ କରେ: ଧୂରା ଖର୍ଚ୍ଚ କେବଳ `core_cnt²` ଟି ରିଂ-ହେଡ୍ ଓ `core_cnt` ଟି ୱେକ-ଗେଟ୍, ପ୍ରକୃତ ଖର୍ଚ୍ଚ ସକ୍ରିୟ ଦିଗାବସ୍ତ ଯୁଗଳ ସହ ବୃଦ୍ଧି ପାଏ। ନିଷ୍କୃଷ୍ଟ କୋର୍ ଯୁଗଳ ନେହୁଁ ସ୍ଲଟ୍ ବୀଣୀକରଣ କରେ ନାହିଁ, କାଶ୍-ଲାଇନ୍ କମ୍ପିଟେସନ୍ ମଧ୍ୟ ସୃଷ୍ଟି କରେ ନାହିଁ।

ସ୍ଲିପ୍-ଏଜ୍ ଡିଜାଇନ୍ ଦୁଇ ପାର୍ଶ୍ୱର ଖର୍ଚ୍ଚ ଅସମତାକୁ ଧ୍ୟାନରେ ରଖି ତିଆରି ହୋଇଛି। ପ୍ରୋଡ୍ୟୁସର ପ୍ରତ୍ୟେକ ସନ୍ଦେଶରେ କେବଳ ଗୋଟିଏ `light_barrier` ଓ ଗୋଟିଏ ଅବସ୍ଥା-ରିଡ୍ ଚାଳିତ କରେ; ଯେତେବେଳେ ଲକ୍ଷ୍ୟ `CORE_RUNNING` କିମ୍ବା `CORE_NOTIFIED` ଅବସ୍ଥାରେ ଅଛି, କୌଣସି ସିଷ୍ଟମ୍ କଲ୍ ଉତ୍ସାହିତ ହୁଏ ନାହିଁ; କନ୍ସ୍ୟୁମର ପ୍ରତ୍ୟେକ ସସ୍ପେନ୍ସନ୍‌ରେ କେବଳ ଗୋଟିଏ `heavy_barrier` ଚାଳିତ କରେ, ଏବଂ ସ୍ଲିପ୍-ସ୍ଟେଟ୍‌ରେ ପ୍ରବେଶ ପରେ କ୍ୟୁ-ରିଚେକ୍ ଦ୍ୱାରା ଲୋଷ୍ଟ-ୱେକ୍ ୱିଣ୍ଡୋକୁ ବନ୍ଦ କରିଦିଏ। କେବଳ `CORE_SLEEPING` ରୁ `CORE_PENDING` କୁ କ୍ଲେମ୍ କରିଥିବା ପ୍ରୋଡ୍ୟୁସର ହିଁ ବ୍ୟାକ୍‌ଏଣ୍ଡ୍ ୱେକଅପ୍ କଲ୍ କରେ, ବ୍ୟାକ୍‌ଏଣ୍ଡ୍ ଗ୍ରହଣ ପରେ ହିଁ `CORE_NOTIFIED` ପ୍ରକାଶ ହୁଏ; ବିଫଳ ହେଲେ ଏଜ୍‌କୁ `CORE_SLEEPING` କୁ ପଶାପାଶାଯାଏ, ପରବର୍ତ୍ତୀ ପ୍ରୋଡ୍ୟୁସରର ନୋଟିଫିକେସନ୍ ଏହି ୱେକଅପ୍‌କୁ ପୁଣି ଆରମ୍ଭ କରେ। `CORE_PENDING` ର ଟି-ଅ-ଫ୍ଲାାଇଟ୍ କ୍ଲେମ୍‌ ସହ ଟକ୍କର ହୋଇଥିବା ପ୍ରୋଡ୍ୟୁସର ତାହା ସ୍ଥିର ହେବା ପର୍ଯ୍ୟନ୍ତ ଅପେକ୍ଷା କରେ, ତେଣୁ «କ୍ଲେମ୍ ହୋଇଛି କିନ୍ତୁ କେବେ ପହଞ୍ଚିନି» ଏଭଳି ଏଜ୍‌କୁ ନୋଟିଫାଇଡ୍ ଭାବେ ଧରିବାର ସମ୍ଭାବନା ନାହିଁ। ଗେଟ୍ ପ୍ରତ୍ୟେକ କୋର୍ ପାଇଁ ସ୍ୱତନ୍ତ୍ର କାଶ୍-ଲାଇନ୍ରେ ଭର୍ତ୍ତୀ ହୁଏ, ଗୋଟିଏ ପ୍ରୋଡ୍ୟୁସରର ନୋଟିଫିକେସନ୍ ପାଡ଼ୋସୀ କୋର୍‌ର ସ୍ଲିପ୍-ସ୍ଟେଟ୍‌କୁ ଇନଭାଲିଡେଟ୍ କରିବ ନାହିଁ।

ସକେଟ୍ ସ୍ଥାନାନ୍ତର ଦ୍ୱି-ନମୁନା ଯାଦୂ ଚୟନ ବ୍ୟବହାର କରେ: ପ୍ରତ୍ୟେକ ସମୟରେ କେବଳ ଦୁଇଟି କୋର୍‌ର ରିଲାକ୍ସ୍ଡ୍ ଗଣନା ପଢ଼ା ହୁଏ ଓ ହାଲୁକାକୁ ବାଛିଯାଏ, ସାର୍ବଜନୀନ ଲକ୍ ଆବଶ୍ୟକ ନାହିଁ, ସମସ୍ତ କୋର୍‌ର ଆଟମିକ୍ ସ୍ନାପଷଟ୍ ମଧ୍ୟ ଆବଶ୍ୟକ ନାହିଁ। `CoreLoadTable` ର ଗଣକ ଗୋଟିଏ ଅପରାଗୋଟିଏ ସ୍ୱାଧୀନ, ଚୟନ ଫଳାଫଳ କେବଳ ସ୍ଥାନାନ୍ତର ପରାମର୍ଶ ନୁହେଁ ସମନ୍ୱୟ ବିନ୍ଦୁ ନୁହେଁ; ପ୍ରକୃତ ସଠିକତା `OwnedConnGuard` ଦ୍ୱାରା ନିଶ୍ଚିତ, ରିଙ୍ଗ ପୂର୍ଣ୍ଣ, ବତିଲ୍ ଓ ବନ୍ଦ — ତିନି ଅବସ୍ଥାରେ ମଧ୍ୟ ଏନଭେଲପ୍ ବିନାଶ ସମୟରେ ସଠିକ୍ ଭାବେ ଗୋଟିଏ ଦଖଳ ପୁଣିପାରିତ ହୁଏ। ଚୟନକାରୀ ଅବସ୍ଥା ପୋର୍ଟ ସହିତ ସେହି କୋରେ ରହେ, `PowerOfTwo` ଓ `RoundRobin` ସ୍ଥିର ସମୟରେ, `LeastLoaded` ରେଖୀୟ ସ୍କାନ୍ରେ।
