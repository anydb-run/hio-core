# hio_mesh

hio ਰਨਟਾਈਮ ਦਾ ਕ੍ਰੋ-ਕੋਰ ਕਮਿਊਨਿਕੇਸ਼ਨ ਲੇਅਰ, ਸ਼ੇਅਰਡ ਮੈਮੋਰੀ ਮਲਟੀ-ਕੋਰ ਅਤੇ ਥ੍ਰੈਡ-ਬਾਊਂਡਡ ਰਨਟਾਈਮ ਲਈ। ਇਹ ਹਰ ਕੋਰ ਜੋੜੇ ਲਈ ਇੱਕ ਦਿਸ਼ਾ-ਬੱਧ ਸਿੰਗਲ-ਪ੍ਰੋਡਿਊਸਰ ਸਿੰਗਲ-ਕੰਯੂਮਰ ਚੈਨਲ ਰੱਖਦਾ ਹੈ, ਹਰ ਕੋਰ ਲਈ ਇੱਕ ਇਨਬਾਕਸ ਜਿਸ ਵਿੱਚ ਬਾਹਰੀ ਪ੍ਰੋਡਿਊਸਰ ਏਕਸਾਰ ਲਿਖ ਸਕਦੇ ਹਨ, ਅਤੇ ਸਲੀਪ ਐੱਜ ਨਾਲ ਕ੍ਰੋ-ਕੋਰ ਵੇਕਅੱਪ ਦਾ ਸਹਿ-ਕਾਰੀ ਨਿਰਧਾਰਿਤ ਕਰਦਾ ਹੈ।

ਚੈਨਲਾਂ ਅਤੇ ਆਉਣ ਵਾਲੇ ਡੱਬਿਆਂ ਦੇ ਉੱਪਰ ਤਿੰਨ ਉਪ-ਪ੍ਰਣਾਲੀਆਂ ਪ੍ਰਦਾਨ ਕੀਤੀਆਂ ਗਈਆਂ ਹਨ: `SockDispatcher` ਸੁਣਨ ਵਾਲੇ ਪਾਸੇ ਤੋਂ ਮਿਲੇ ਬਿਨਾਂ ਬੰਨ੍ਹੇ ਸਾਕੇਟਾਂ ਨੂੰ ਲੋਡ-ਸੰਤੁਲਨ ਅਨੁਸਾਰ ਵੱਖ-ਵੱਖ ਕੋਰਾਂ ਵਿੱਚ ਵੰਡਦਾ ਹੈ; `SpawnHub` ਹਰ ਕੋਰ ਲਈ ਆਉਣ ਵਾਲੇ ਡੱਬੇ ਬਣਾਉਂਦਾ ਹੈ ਅਤੇ ਉਨ੍ਹਾਂ ਨੂੰ ਵਰਕਰਾਂ ਅਤੇ ਕਲਾਇੰਟਾਂ ਵਿੱਚ ਵੰਡਦਾ ਹੈ, ਜਦਕਿ `SpawnClient::spawn_on` `!Send` ਫਿਊਚਰ ਨੂੰ ਨਿਰਧਾਰਤ ਕੋਰ ਉੱਤੇ ਨਿਫ਼ਰਤ ਕਰਨ ਲਈ ਭੇਜਦਾ ਹੈ; `Sharded<T>` ਹਰ ਕੋਰ ਲਈ ਆਪਣੇ ਵਿਸ਼ੇਸ਼ ਥ੍ਰੈੱਡ ਉੱਤੇ `!Send` ਸੇਵਾ ਦਾ ਇੱਕ ਇੰਸਟੈਂਸ ਰੱਖਦਾ ਹੈ ਅਤੇ ਕੋਰਾਂ ਦੇ ਵਿਚਕਾਰ ਕਾਲਾਂ ਲਈ ਪ੍ਰਵੇਸ਼-ਬਿੰਦੂ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। `Sharded` ਸਿੱਧਾ ਹਰ ਸ਼ਾਰਡ ਦੇ ਅੰਦਰਲੇ `SpawnInbox` ਅਤੇ ਜਗਾਉਣ ਵਾਲੇ ਸਲਾਟ `WakeSlot` ਦੀ ਵਰਤੋਂ ਕਰਦਾ ਹੈ, `SpawnHub` ਜਾਂ `WakeMatrix` ਰਾਹੀਂ ਨਹੀਂ। ਇਹ ਸਾਰੇ ਰਸਤੇ ਕੇਵਲ ਮਾਲਕੀ ਹੀ ਪਾਰਗਮਨ ਕਰਦੇ ਹਨ, ਕਾਰਜਾਂ ਦੀ ਸਥਿਤੀ ਸਾਂਝੀ ਨਹੀਂ ਕਰਦੇ।

## ਕੋਰ ਫੀਚਰ

- ਲੇਜ਼ੀ-ਆਲੋਕੇਟਿਡ ਡਾਇਰਕਟਿਡ SPSC ਮੈਟ੍ਰਿਕਸ: `MeshSpscMatrix::new(core_cnt, ring_cap)` ਸਿਰਫ਼ `core_cnt²` `CachePad<LazySpscRing<T>>` ਹੈੱਡਰ ਆਲੋਕੇਟ ਕਰਦਾ ਹੈ, ਸਲੋਟ ਏਰੇਅ ਨੂੰ ਸਿਰਫ਼ ਪਹਿਲੀ ਲਿਖਾਈ ਤੇ ਆਲੋਕੇਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। ਅਣਕਮਿਊਨਿਕੇਟਿਡ ਡਾਇਰਕਟਿਡ ਜੋੜੇ ਅਤੇ ਅਵਰਤਿਊਡ ਡਾਇਗੋਨਲ ਸਲੋਟ ਮੈਮੋਰੀ ਨਹੀਂ ਲੈਂਦੇ। `CachePad` x86_64 ਅਤੇ aarch64 'ਤੇ 128 ਬਾਈਟ ਐਲਾਈਨਮੈਂਟ 'ਤੇ ਹੁੰਦਾ ਹੈ, ਐਡਜ਼ੈਂਟ ਡਾਇਰਕਟਿਡ ਜੋੜੇ ਕੈਸ਼ ਲਾਈਨ ਖੋਹ ਨਹੀਂ ਕਰਦੇ। ਮੈਟ੍ਰਿਕਸ `!Sync` ਹੈ, `split` ਕੋਰ-ਵਾਧੀ ਯੂਨਿਕ `CoreEndpoint` ਕੱਢਦਾ ਹੈ; ਐਂਡਪੋਇੰਟ `Send` ਪਰ `!Sync` ਹੈ, ਜੋ ਯਕੀਨੀ ਬਣਾਉਂਦਾ ਹੈ ਕਿ ਹਰ ਰਿੰਗ 'ਚ ਸਿਰਫ਼ ਇੱਕ ਪ੍ਰੋਡਿਊਸਰ ਥ੍ਰੇਡ ਅਤੇ ਇੱਕ ਕੰਜਿਊਮਰ ਥ੍ਰੇਡ ਹੋਵੇ।
- ਸ਼ਾਰਡ ਕੀਤਾ ਬਿਨਾਂ-ਡੱਬੇ MPSC ਆਉਣ ਵਾਲਾ ਡੱਬਾ: `MpscInbox<T>` ਮੁੱਲਾਂ ਨੂੰ ਸਿੱਧਾ `hio_queue::MpscSeg<T>` ਵਿੱਚ ਸੰਭਾਲਦਾ ਹੈ; ਪਹਿਲੀ ਵਾਰ ਕਤਾਰ ਵਿੱਚ ਪਾਉਣ ਤੋਂ ਪਹਿਲਾਂ ਕੋਈ ਐਲੋਕੇਸ਼ਨ ਨਹੀਂ ਕਰਦਾ, ਸਥਿਰ ਟ੍ਰੈਫਿਕ ਵਿੱਚ 64-ਸਲਾਟ ਬਲਾਕਾਂ ਨੂੰ ਮੁੜ ਵਰਤਦਾ ਹੈ ਅਤੇ ਦੋ ਬੈਕਅੱਪ ਬਲਾਕ ਰੱਖਦਾ ਹੈ, ਇਸ ਲਈ ਹਰ ਸੁਨੇਹੇ ਨੂੰ ਵੱਖਰੇ ਡੱਬੇ ਵਿੱਚ ਪੈਕ ਕਰਨ ਦੀ ਲੋੜ ਨਹੀਂ ਰਹਿੰਦੀ। ਕਤਾਰ ਵਿੱਚ ਪਾਉਣ ਵੇਲੇ ਪਹਿਲਾਂ `pending_cnt.fetch_add(1, Release)` ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਫਿਰ ਮੁੱਲ ਲਿਖਿਆ ਜਾਂਦਾ ਹੈ; ਨੀਂਦ ਦੀ ਸੀਮਾ ਉੱਤੇ ਮੁੜ-ਜਾਂਚ ਨਾਲ ਪ੍ਰਕਾਸ਼ਿਤ ਹੋ ਰਹੇ ਤੱਤ ਖੋਹਲੇ ਨਹੀਂ ਜਾਂਦੇ। `try_pop` ਨਾਲ ਕੱਢਣ ਤੋਂ ਬਾਅਦ `fetch_sub(1, Release)` ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਪਹਿਲਾਂ ਹੀ ਥਾਂ ਰੱਖੇ ਪਰ ਪ੍ਰਕਾਸ਼ਿਤ ਨਾ ਹੋਏ ਤੱਤ ਮਿਲਣ ’ਤੇ ਇਹ ਖਾਲੀ ਚੱਕਰ ਕੱਟਣ ਦੀ ਬਜਾਏ ਪਿੱਛੇ ਹਟ ਜਾਂਦਾ ਹੈ, ਅਤੇ `trim_spare` ਬੈਕਅੱਪ ਬਲਾਕ ਵਾਪਸ ਕਰ ਸਕਦਾ ਹੈ। ਉਤਪਾਦਕ ਹੈਂਡਲ `MpscPush<'_, T>` ਅਤੇ `InboxTx<T>` `Sync` ਲਾਗੂ ਕਰਦੇ ਹਨ, ਜਿਸ ਨਾਲ ਕਈ ਉਤਪਾਦਕ ਸਾਂਝੇ ਤੌਰ ’ਤੇ ਲਿਖ ਸਕਦੇ ਹਨ; `InboxRx<T>` ਅਤੇ `MpscInbox` ਇੱਕ-ਬਾਈਟ ਲੌਕ-ਰਹਿਤ ਜਗਾਉਣ ਵਾਲੇ ਸਲਾਟ `InboxWaker` ਰਾਹੀਂ ਬਿਨਾਂ ਪੋਲਿੰਗ ਵਾਲੇ `recv_async` ਅਤੇ `drain_async` ਪ੍ਰਦਾਨ ਕਰਦੇ ਹਨ।
- ਸਲੀਪ ਐੱਜ ਵੇਕਅੱਪ: `CoreWakeGate<R>` ਚਾਰ ਸਥਿਤੀਆਂ `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` ਨਾਲ ਦੋਵਾਂ ਪੱਖਾਂ ਦਾ ਸਹਿ-ਕਾਰੀ ਨਿਰਧਾਰਿਤ ਕਰਦਾ ਹੈ, ਸਟੇਟ ਮਸ਼ੀਨ `hio_queue::SleepGate` ਦਾ ਪੁਨਰ-ਉਪਭੋਗ ਕਰਦੀ ਹੈ, ਏਕਸੀਕਿਊਟਰ ਅਤੇ ਹੋਰ hio ਕੰਪੋਨੈਂਟਾਂ ਨਾਲ ਇੱਕੋ Dekker ਐੱਜ ਬੰਦ ਕਰਦੀ ਹੈ। ਪ੍ਰੋਡਿਊਸਰ ਪਹਿਲਾਂ ਸੰਦੇਸ਼ਾ ਪਬਲਿਸ਼ ਕਰਦਾ ਹੈ, `light_barrier` ਚਲਾਉਣ ਤੋਂ ਬਾਅਦ ਸਥਿਤੀ ਪੜ੍ਹਦਾ ਹੈ; ਸਿਰਫ਼ `CORE_SLEEPING -> CORE_PENDING` ਇਹ ਛੋਟੀ ਐੱਜ ਹੀ `RemoteWake` ਨੂੰ ਕਾਲ ਕਰਦੀ ਹੈ ਕਰਨਲ ਵਿੱਚ ਜਾਣ ਲਈ, ਬੈਕਐਂਡ ਆਵੇਜ਼ ਕਰਨ ਤੋਂ ਬਾਅਦ `CORE_NOTIFIED` ਸੈੱਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। `CORE_PENDING` 'ਤੇ ਟੱਕਰ ਖਾਣ ਵਾਲਾ ਪ੍ਰੋਡਿਊਸਰ ਇਸ ਕਲੇਮ ਦੇ ਸੇਟਲ ਹੋਣ ਦੀ ਉਡੀਕ ਕਰਦਾ ਹੈ, ਡੈਲੀਵਰ ਨਹੀਂ ਹੋਏ ਕਲੇਮ ਨੂੰ ਨੋਟੀਫਾਈਡ ਮੰਨ ਕੇ ਨਹੀਂ ਛੱਡਦਾ; ਵੇਕਅੱਪ ਫੇਲ ਹੋਣ 'ਤੇ ਐੱਜ `CORE_SLEEPING` ਵਿੱਚ ਵਾਪਸ ਹੁੰਦੀ ਹੈ, ਅਗਲਾ ਪ੍ਰੋਡਿਊਸਰ (ਜਾਂ ਕਾਲਰ ਰੀਟ੍ਰਾਈ) ਵੇਕਅੱਪ ਮੁੜ ਸ਼ੁਰੂ ਕਰੇਗਾ। ਕੰਯੂਮਰ `prepare_sleep` ਪਹਿਲਾਂ ਸਲੀਪ ਸਥਿਤੀ ਵਿੱਚ ਜਾਂਦਾ ਹੈ (ਇਹ ਓਪਰੇਸ਼ਨ ਆਪਣੇ ਨਾਲ ਪੂਰੇ ਪ੍ਰੋਸੈਸ ਦਾ ਰਾਈਟ ਬਫਰ ਫਲਸ਼ ਕਰਦਾ ਹੈ), ਫਿਰ ਕੀਊ ਦਾ ਰੀ-ਚੈੱਕ ਕਰਦਾ ਹੈ, ਸਿਰਫ਼ ਅਸਲ ਵਿੱਚ ਕੋਈ ਕੰਮ ਨਾ ਹੋਵੇ ਤਾਂ ਟੁੱਕਣ ਦੀ ਇਜਾਜ਼ਤ ਹੁੰਦੀ ਹੈ; ਟੁੱਕਣ ਤੋਂ ਵਾਪਸੀ ਤੋਂ ਬਾਅਦ `finish_sleep` ਕਾਲ ਕਰਦਾ ਹੈ। `WakeMatrix<R>` ਹਰ ਕੋਰ ਲਈ ਇੱਕ ਸੁਤੰਤਰ ਕੈਸ਼-ਲਾਈਨ-ਅਲਾਈਨਡ ਗੇਟ ਸੰਭਾਲਦੀ ਹੈ, `new` ਨਾਲ ਸੁਤੰਤਰ ਸਥਿਤੀ ਬਣਾਈ ਜਾ ਸਕਦੀ ਹੈ, ਜਾਂ `new_with_state` ਨਾਲ ਏਕਸੀਕਿਊਟਰ ਦਾ `CoreState` ਸਾਂਝਾ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ।
- ਦੂਰਸਥ ਤੌਰ ’ਤੇ `!Send` ਫਿਊਚਰ ਨਿਫ਼ਰਤ ਕਰਨਾ: `SpawnClient::spawn_on` ਦੀਆਂ ਸ਼ਰਤਾਂ `F: AsyncFnOnce() -> T + Send + 'static` ਅਤੇ `T: Send + 'static` ਹਨ; ਕਲੋਜ਼ਰ ਦਾ ਵਾਤਾਵਰਣ ਅਤੇ ਆਉਟਪੁੱਟ ਥ੍ਰੈੱਡਾਂ ਦੇ ਵਿਚਕਾਰ ਪਾਰਗਮਨਯੋਗ ਹੋਣੇ ਚਾਹੀਦੇ ਹਨ, ਪਰ ਟੀਚਾ ਕੋਰ ਵਿੱਚ ਬਣਾਏ ਕਲੋਜ਼ਰ ਦਾ ਫਿਊਚਰ `!Send` ਹੋ ਸਕਦਾ ਹੈ ਅਤੇ ਉਹ `Rc`, `Cell` ਜਾਂ `RefCell` ਰੱਖ ਸਕਦਾ ਹੈ। ਟੀਚਾ ਕੋਰ ਆਪਣੇ ਥ੍ਰੈੱਡ ਦੇ `CoreContext` ਵਿੱਚ ਦਾਖ਼ਲ ਹੋਣ ਤੋਂ ਬਾਅਦ ਕਲੋਜ਼ਰ ਨਿਫ਼ਰਤ ਕਰਦਾ ਹੈ ਅਤੇ `try_spawn_local` ਰਾਹੀਂ ਫਿਊਚਰ ਨੂੰ ਸ਼ਡਿਊਲ ਕਰਦਾ ਹੈ; panic ਨੂੰ ਕਾਬੂ ਕਰਕੇ `MeshError::TaskPanicked` ਵਿੱਚ ਬਦਲ ਦਿੱਤਾ ਜਾਂਦਾ ਹੈ। ਨਤੀਜਾ `RemoteJoinHandle<T>` ਰਾਹੀਂ ਵਾਪਸ ਆਉਂਦਾ ਹੈ, ਜੋ `hio_queue::Oneshot` ਉੱਤੇ ਆਧਾਰਿਤ ਲੌਕ-ਰਹਿਤ ਇੱਕ-ਮੁੱਲ ਚੈਨਲ ਹੈ। ਟੀਚਾ ਕੋਰ ਨਤੀਜਾ ਜਾਰੀ ਕਰਦੇ ਸਮੇਂ ਲੌਕ ਨਹੀਂ ਲਗਾਉਂਦਾ, ਇਸ ਲਈ ਉਡੀਕ ਮੂਲ ਕੋਰ, ਕਿਸੇ ਤੀਜੇ ਕੋਰ ਜਾਂ ਬਾਹਰੀ ਐਕਸਿਕਿਊਟਰ ਉੱਤੇ ਕੀਤੀ ਜਾ ਸਕਦੀ ਹੈ; ਹੈਂਡਲ ਨੂੰ ਛੱਡਣ ਨਾਲ ਸਿਰਫ਼ ਉਡੀਕ ਰੱਦ ਹੁੰਦੀ ਹੈ, ਕਾਰਜ ਰੱਦ ਨਹੀਂ ਹੁੰਦਾ। ਕਾਰਜ ਪਹਿਲਾਂ ਕਤਾਰ ਵਿੱਚ ਪੈਂਦਾ ਹੈ ਅਤੇ ਫਿਰ ਜਗਾਇਆ ਜਾਂਦਾ ਹੈ, ਇਸ ਲਈ `spawn_on` `(RemoteJoinHandle<T>, Result<()>)` ਵਾਪਸ ਕਰਦਾ ਹੈ: ਬਾਹਰੀ ਭਾਗ ਸਿਰਫ਼ ਦਰਸਾਉਂਦਾ ਹੈ ਕਿ ਕਾਰਜ ਕਤਾਰ ਵਿੱਚ ਨਹੀਂ ਪਿਆ, ਜਦਕਿ ਅੰਦਰੂਨੀ ਭਾਗ ਕਤਾਰ ਵਿੱਚ ਪਏ ਕਾਰਜ ਦੇ ਜਗਾਉਣ ਦਾ ਨਤੀਜਾ ਦੱਸਦਾ ਹੈ। ਜਗਾਉਣ ਵਿੱਚ ਅਸਫਲਤਾ ਹੋਣ ’ਤੇ `MeshError::WakeFailed` ਵਾਪਸ ਆਉਂਦਾ ਹੈ; ਕਾਰਜ ਫਿਰ ਵੀ ਆਉਣ ਵਾਲੇ ਡੱਬੇ ਵਿੱਚ ਰਹਿੰਦਾ ਹੈ ਅਤੇ ਹੈਂਡਲ ਵੈਧ ਰਹਿੰਦਾ ਹੈ। ਕਾਲ ਕਰਨ ਵਾਲਾ `SpawnClient::notify` ਨਾਲ ਜਗਾਉਣ ਦੀ ਕੋਸ਼ਿਸ਼ ਮੁੜ ਕਰਕੇ ਹੈਂਡਲ ਨੂੰ ਆਮ ਤਰੀਕੇ ਨਾਲ await ਕਰਕੇ ਨਤੀਜਾ ਪ੍ਰਾਪਤ ਕਰ ਸਕਦਾ ਹੈ; ਦੁਬਾਰਾ ਭੇਜਣ ਦੀ ਲੋੜ ਨਹੀਂ ਅਤੇ ਨਤੀਜਾ ਵੀ ਗੁੰਮ ਨਹੀਂ ਹੁੰਦਾ।
- ਸਮਮਿਤ ਸ਼ਾਰਡਿੰਗ ਕੰਟੇਨਰ: `Sharded<T>` ਹਰ ਕੋਰ ਲਈ ਉਸਦੇ ਖ਼ਾਸ ਥ੍ਰੈੱਡ ਉੱਤੇ ਇੱਕ `!Send` ਸਰਵਿਸ ਇੰਸਟੈਂਸ ਬਣਾਉਂਦਾ ਹੈ; `invoke_on` / `invoke_on_all` / `map_reduce` ਕੋਰਾਂ ਦੇ ਪਾਰ ਕਾਲ ਕਰਕੇ ਨਤੀਜੇ ਇਕੱਠੇ ਕਰਦੇ ਹਨ, ਅਤੇ `stop` ਪਹਿਲਾਂ ਟਾਸਕ ਖ਼ਾਲੀ ਕਰਕੇ ਫਿਰ ਇੱਕ-ਇੱਕ ਕਰਕੇ ਸਰੋਤ ਵਾਪਸ ਲੈਂਦਾ ਹੈ। `invoke_on` ਸਿਰਫ਼ ਇੱਕ ਵਾਰ ਜਗਾਉਣ ਸੰਕੇਤ ਭੇਜਦਾ ਹੈ: ਟਾਸਕ ਨੂੰ ਉਸ ਸ਼ਾਰਡ ਦੇ `SpawnInbox` ਵਿੱਚ ਲਿਖੇ ਜਾਣ ਤੋਂ ਬਾਅਦ, ਸ਼ਾਰਡ ਦਾ ਆਪਣਾ ਰੂਟ ਵੇਕਰ ਟਾਰਗੇਟ Future ਨੂੰ ਨਿਸ਼ਾਨਬੱਧ ਕਰਦਾ ਹੈ ਅਤੇ ਲੂਪ ਨੂੰ ਜਗਾਉਂਦਾ ਹੈ; ਸ਼ਾਰਡ ਲੂਪ ਅਤੇ ਸਟਾਪ ਸਿਗਨਲ ਇੱਕੋ ਅੰਦਰੂਨੀ ਲੌਕ-ਫ੍ਰੀ ਵੇਕ ਸਲਾਟ `WakeSlot` ਸਾਂਝਾ ਕਰਦੇ ਹਨ, ਪੁਰਾਣੇ ਵੇਕਰ ਨੂੰ ਬਦਲਦੇ ਸਮੇਂ ਸਿਰਫ਼ ਪੁਰਾਣਾ ਬੋਕਸ ਰਿਟਾਇਰਮੈਂਟ ਲਿੰਕਡ ਲਿਸਟ ਵਿੱਚ ਜੋੜਿਆ ਜਾਂਦਾ ਹੈ ਅਤੇ ਸਲਾਟ ਦੇ ਡਿਸਟ੍ਰਕਸ਼ਨ ਉੱਤੇ ਹੀ ਮੁਕਤ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। ਸਟਾਰਟ-ਐਂਟਰੀ ਤਿੰਨ ਪੱਧਰਾਂ ਵਿੱਚ ਹੈ: `start_with` ਇਕਾਈ ਪੈਰਾਮੀਟਰ ਨਾਲ ਸ਼ੁਰੂ ਕਰਦਾ ਹੈ, `start_with_arg` ਹਰ ਕੋਰ ਲਈ ਪੈਰਾਮੀਟਰ ਲੈਂਦਾ ਹੈ, ਅਤੇ `start_with_enter` ਡ੍ਰਾਈਵਰ ਬਣਨ ਤੋਂ ਬਾਅਦ ਇੱਕ ਐਂਟਰੀ ਗਾਰਡ ਸਥਾਪਤ ਕਰਦਾ ਹੈ ਜੋ ਵਰਕ ਥ੍ਰੈੱਡ ਦੇ ਜੀਵਨਕਾਲ ਤੱਕ ਰਹਿੰਦਾ ਹੈ, `init` ਅਤੇ ਸਾਰੀਆਂ ਕਾਲਾਂ ਨੂੰ ਓਵਰਰਾਈਟ ਕਰਦਾ ਹੈ; `start_with_enter_tick` ਸ਼ਾਰਡ ਐਕਸ਼ੀਕਿਊਟਰ ਨੂੰ ਕਾਲ ਕਰਨ ਵਾਲੇ ਪਾਸੇ ਦੇ ਰਨਟਾਈਮ ਦੀ ਟਾਈਮਰ ਸਕੇਲ ਅੱਗੇ ਵੱਲੋਰਤਣ ਦਿੰਦਾ ਹੈ। `core_cnt`, `stop` ਅਤੇ `stop_blocking` ਕ੍ਰਮਵਾਰ ਸ਼ਾਰਡਾਂ ਦੀ ਗਿਣਤੀ ਅਤੇ ਅਸਿੰਕਰਨਸ ਜਾਂ ਸਿੰਕਰਨਸ ਬੰਦੀ ਬਾਰੇ ਪੁੱਛਦੇ ਹਨ।
- ਸਾਕੇਟ ਵੰਡ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ਕੋਰਾਂ ਦੀ ਗਿਣਤੀ, ਰਿੰਗ ਸਮਰੱਥਾ, ਵੇਕਿੰਗ ਮੈਟ੍ਰਿਕਸ ਅਤੇ ਚੋਣ ਰਣਨੀਤੀ ਨੂੰ ਸਥਿਰ ਕਰਦਾ ਹੈ; `split` ਹਰ ਕੋਰ ਨੂੰ ਇੱਕ `SockCorePort`, ਸਾਂਝਾ `Arc<CoreLoadTable>` ਅਤੇ `Arc<WakeMatrix<R>>` ਦਿੰਦਾ ਹੈ। `CoreLoadTable` ਵਿੱਚ ਹਰ ਕੋਰ ਲਈ ਕੈਸ਼-ਲਾਈਨ-ਅਲਾਈਨ ਕੀਤੀ ਇੱਕ `AtomicU32` ਹੁੰਦੀ ਹੈ; `SelectPolicy::PowerOfTwo` ਸਿਰਫ਼ ਦੋ ਰਿਲੈਕਸਡ ਰੀਡ ਕਰਕੇ ਸਥਿਰ ਸਮੇਂ ਵਿੱਚ ਟਾਰਗੇਟ ਚੁਣਦਾ ਹੈ, `RoundRobin` ਪੋਰਟ-ਨਿੱਜੀ ਕਰਸਰ ਵਰਤਦਾ ਹੈ, ਅਤੇ `LeastLoaded` ਲੀਨੀਅਰ ਸਕੈਨ ਕਰਦਾ ਹੈ; ਰੈਂਡਮ ਸਰੋਤ `fastrand::Rng` ਹੈ ਅਤੇ ਸੀਡ ਕਾਲ ਕਰਨ ਵਾਲੇ ਪਾਸੇ ਦੁਆਰਾ ਦਿੱਤਾ ਜਾਂਦਾ ਹੈ। ਹਰ ਵੰਡ ਵਿੱਚ ਪਹਿਲਾਂ `OwnedConnGuard::acquire` ਟਾਰਗੇਟ ਲੋਡ ਸਲਾਟ ਕਬਜ਼ੇ ਵਿੱਚ ਲੈਂਦਾ ਹੈ; ਰਿੰਗ ਭਰ ਜਾਣ, ਕੈਂਸਲ ਹੋਣ ਜਾਂ ਬੰਦ ਹੋਣ ਉੱਤੇ ਇਹ ਐਨਵਲਪ ਦੇ ਡਿਸਟ੍ਰਕਸ਼ਨ ਨਾਲ ਆਪਣੇ ਆਪ ਰੋਲਬੈਕ ਹੋ ਜਾਂਦਾ ਹੈ। ਟਾਰਗੇਟ ਕੋਰ `try_recv_from` ਜਾਂ `drain_inbox` ਰਾਹੀਂ `AdoptedSock<S>` ਪ੍ਰਾਪਤ ਕਰਦਾ ਹੈ; ਸਾਕੇਟ ਦੇ ਜੀਵਨਕਾਲ ਦੌਰਾਨ ਲੋਡ ਗਿਣਤੀ ਕਾਇਮ ਰਹਿੰਦੀ ਹੈ, ਅਤੇ ਗਾਰਡ ਰਿਲੀਜ਼ ਹੋਣ ਤੋਂ ਬਾਅਦ ਉਸ ਕੋਰ ਦੀ ਗਿਣਤੀ ਇੱਕ ਘਟਾ ਦਿੱਤੀ ਜਾਂਦੀ ਹੈ, ਜੇ ਹੋਰ ਕੋਈ ਕਨੈਕਸ਼ਨ ਨਾ ਹੋਵੇ ਤਾਂ ਸਿਫ਼ਰ ਹੋ ਜਾਂਦੀ ਹੈ। `dispatch_to` ਸਿੱਧਾ ਨਿਰਧਾਰਤ ਕੋਰ ਉੱਤੇ ਡਿਲਿਵਰ ਕਰਦਾ ਹੈ, `try_recv_envelope_from` ਗਾਰਡ ਵਾਲਾ `SockEnvelope<S>` ਵਾਪਸ ਲੈਂਦਾ ਹੈ; `new_from_remote_li` ਹਰ ਕੋਰ ਦੇ ਵੇਕਿੰਗ ਹੈਂਡਲ ਦੀ ਵਰਤੋਂ ਕਰਕੇ ਸਿੱਧਾ ਡਿਸਪੈਚਰ ਬਣਾਉਂਦਾ ਹੈ, ਅਤੇ `load_table` / `wake_gate` / `has_pending` ਵਰਕ ਥ੍ਰੈੱਡਾਂ ਨੂੰ ਜਾਣਕਾਰੀ ਪੁੱਛਣ ਲਈ ਉਪਲਬਧ ਹਨ।

## ਫਾਈਲ ਲੇਆਊਟ

- `src/lib.rs`: ਮੌਡਿਊਲ ਡਿਕਲੇਰੇਸ਼ਨ, crate ਰੁੱਟ ਰੀ-ਐਕਸਪੋਰਟ, crate-ਲੈਵਲ ਡੌਕਿਊਮੈਂਟੇਸ਼ਨ ਅਤੇ ਗਲੋਬਲ ਲਿੰਟ ਬਾਊਂਡਸ।
- `src/error.rs`: `MeshError` ਦੇ ਹਰ ਫੈਲਿਊਰ ਬ੍ਰਾਂਚ ਅਤੇ `Result<T>` ਐਲੀਅਸ।
- `src/spsc.rs`: `MeshSpscMatrix` ਅਤੇ ਕੋਰ-ਵਾਧੀ ਐਂਡਪੋਇੰਟ `CoreEndpoint`।
- `src/mpsc.rs`: `MpscInbox` ਅਤੇ ਪ੍ਰੋਡਿਊਸਰ ਹੈਂਡਲ `MpscPush`।
- `src/wake.rs`: `CoreWakeGate` ਚਾਰ-ਸਥਿਤੀ ਐੱਜ ਅਤੇ `WakeMatrix`।
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` ਅਤੇ `hio_queue::Oneshot` 'ਤੇ ਅਧਾਰਿਤ `RemoteJoinHandle`।
- `src/sharded/`: `Sharded<T>` ਸਮਮਿਤ ਸ਼ਾਰਡਿੰਗ ਕੰਟੇਨਰ ਹੈ, ਜਿਸ ਵਿੱਚ ਹਰ ਸ਼ਾਰਡ ਦਾ ਇਨਬਾਕਸ, ਵੇਕ ਸਲਾਟ, ਸਟਾਰਟਅੱਪ ਹੈਂਡਸ਼ੇਕ, ਸਟਾਪ ਸਿਗਨਲ ਅਤੇ ਵਰਕ ਥ੍ਰੈੱਡ ਜੀਵਨਚੱਕਰ ਸ਼ਾਮਲ ਹਨ; ਵਰਕ ਥ੍ਰੈੱਡ ਸਟੈਕ ਦਾ ਹੇਠਲਾ ਹੱਦ ਰਨਟਾਈਮ ਨਾਲ ਇੱਕੋ ਜਿਹੀ ਰਹਿੰਦੀ ਹੈ।
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ਅਤੇ `SelectPolicy`।
- `examples/spawn_dispatch.rs`: ਰਿਮੋਟ `!Send` ਫਿਊਚਰ ਚਲਾਉਣਾ ਅਤੇ ਕੋਰ-ਵਾਧੀ ਸਾਕੇਟ ਡਿਸਪੈਚ ਦਾ ਪੂਰਾ ਡੈਮੋ।

## ਵਰਤੋਂ ਅਤੇ ਇੰਟਰਫੇਸ

ਹੇਠ ਦਿੱਤਾ ਪੂਰਾ ਚਲਾਇਆ ਜਾਣ ਯੋਗ ਏਗਜ਼ੈਂਪਲ `examples/spawn_dispatch.rs` ਨਾਲ ਜੁੜਦਾ ਹੈ:

```rust
//! ਕੰਯੂਨਿੰਗ ਕੋਰ 'ਤੇ `!Send` future ਚਲਾਓ, ਅਤੇ mesh ਦੇ ਕੋਰਾਂ ਵਿਚਕਾਰ ਸੋਕਟ ਵੰਡੋ।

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

/// ਰਿਮੋਟ-ਸਪਾਊਨਡ ਵਰਕਰ ਕੋਰ ਲੈਵੋ।
const SPAWN_CORE: usize = 0;

/// ਡਿਸਪੈਚਰ ਨੂੰ ਸੌਂਪੇ ਸੋਕਟਾਂ ਦੀ ਗਿਣਤੀ।
const CONN_CNT: usize = 16;

/// ਡਿਸਪੈਚਰ ਦੁਆਰਾ ਕਵਰ ਕੀਤੇ ਕੋਰਾਂ ਦੀ ਗਿਣਤੀ।
const CORE_CNT: usize = 3;

/// ਰਿੰਗ ਕੈਪਾਸਿਟੀ: ਹਰ ਡਿਸਪੈਚਡ ਸੋਕੇਟ ਫਿੱਟ ਹੋ ਜਾਵੇਗਾ, ਕੀਊ-ਫੁੱਲ ਰੋਲਬੈਕ ਨਹੀਂ।
const RING_CAP: usize = CONN_CNT;

/// ਹਰ ਰਾਊਂਡ ਵਿੱਚ ਵਰਕਰ ਥ੍ਰੈਡ ਦੁਆਰਾ ਪ੍ਰੋਸੈਸ ਕੀਤੇ ਜੋਬ ਅਤੇ ਟਾਸਕ ਬਜੈਟ।
const BUDGET: usize = 32;

/// ਲੀਨੀਅਰ ਸੋਕੇਟ ਸਿਮੂਲੇਟ: `Copy` ਨਹੀਂ, ਇਸ ਲਈ ਡਿਸਪੈਚ ਕਦੇ ਅਸਲ ਦਸਕ੍ਰਿਪਟਰ ਵਾਂਗ ਮੁੱਵੇ ਜਾਂਦਾ ਹੈ।
struct MockUnboundSock {
  /// ਫਾਈਲ ਦੈਸਕ੍ਰਿਪਟਰ ਦੀ ਥਾਂ 'ਤੇ ਯੂਨਿੱਕ ਆਈਡੈਂਟੀਫਾਇਰ।
  fd_id: usize,
}

/// ਸੋਕੇਟ ਆਈਡੀ ਤੋਂ ਡੈਰਾਈਵਡ ਡੀਟਰਮਿਨਿਸਟਿਕ ਪੀਅਰ ਅਡ੍ਰੈਸ।
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// ਬਾਊਂਡਲੈਸ ਚੈਨਲ 'ਤੇ ਅਧਾਰਿਤ ਵੇਕ ਹੈਂਡਲ।
///
/// ਸਲੀਪ ਰੀ-ਚੈੱਕ ਅਤੇ ਟੁੱਕਣ ਵਿਚਕਾਰ ਜਾਰੀ ਕੀਤਾ ਵੇਕਅੱਪ ਕੀਊ ਵਿੱਚ ਰਹਿੰਦਾ ਹੈ, ਇਸ ਲਈ
/// ਵਰਕਰ ਥ੍ਰੈਡ ਪਹਿਲਾਂ ਹੀ ਹੋ ਚੁੱਕੇ ਨੋਟੀਫਾਕਸ਼ਨ 'ਤੇ ਬਲਾਕ ਨਹੀਂ ਹੋਵੇਗਾ।
#[derive(Clone)]
struct ParkWake {
  /// ਟੁੱਕੇ ਹੋਏ ਵਰਕਰ ਥ੍ਰੈਡ ਨੂੰ ਵੇਕ ਕਰੋ।
  tx: Sender<()>,
}

impl ParkWake {
  /// ਵਰਕਰ ਥ੍ਰੈਡ ਦੁਆਰਾ ਰੱਖੇ ਰਿਸੀਵਰ ਅਤੇ ਸੰਬੰਧਿਤ ਹੈਂਡਲ ਬਣਾਓ।
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// ਕਦੇ ਟੁੱਕਣ ਨਹੀਂ ਵਾਲੇ ਕੋਰ ਲਈ ਹੈਂਡਲ ਬਣਾਓ।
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

/// ਉਡੀਕ ਵਾਲੀ ਥ੍ਰੈਡ 'ਤੇ ਟੁੱਕੇ ਹੋਏ ਲਾਕਲ ਟਾਸਕ ਵੇਕਅੱਪਰ ਛੱਡੋ।
struct ThreadWake {
  /// `block_on` 'ਤੇ ਬਲਾਕ ਹੋਈ ਥ੍ਰੈਡ।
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

/// ਕਾਲਰ ਥ੍ਰੈਡ 'ਤੇ `fut` ਚਲਾਓ ਜੋ ਤਕਮੀਲ ਤੱਕ ਹੋਵੇ।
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

/// ਇੱਕੇ ਕੋਰ ਲਈ ਸਪਾਊਨਡ ਜੋਬ ਅਤੇ ਲਾਕਲ ਟਾਸਕ ਖਾਲੀ ਕਰੋ, ਜਿੱਦਾਂ `stop` ਸੈੱਟ ਨਾ ਹੋਵੇ।
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ਪਹਿਲਾਂ ਕੀਊਡ ਜੋਬਾਂ ਚਲਾਉਂਦਾ ਹੈ, ਫਿਰ ਸਲੀਪ ਗੇਟ ਦੇ ਫੁੱਲ ਬਾਰੀਅਰ ਹੇਠਾਂ
    // ਇਨਬਾਕਸ ਅਤੇ ਲਾਕਲ ਕੀਊ ਦਾ ਰੀ-ਚੈੱਕ ਕਰਦਾ ਹੈ, ਫਿਰ ਤੁੱਕਣ ਦੀ ਇਜਾਜ਼ਤ ਦਿੰਦਾ ਹੈ।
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

/// `SPAWN_CORE` 'ਤੇ `!Send` future ਚਲਾਓ ਅਤੇ ਨਤੀਜੇ ਦੀ ਉਡੀਕ ਕਰੋ।
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // ਅੰਦਰੂਨੀ ਪੱਧਰ ਦਾ ਨਤੀਜਾ-ਰਿਪੋਰਟ ਕਤਾਰ ਵਿੱਚ ਪਾਏ ਟਾਸਕ ਦਾ ਵੇਕਿੰਗ ਨਤੀਜਾ ਦੱਸਦਾ ਹੈ; ਵੇਕਿੰਗ ਦੁਬਾਰਾ ਕੋਸ਼ਿਸ਼ ਕਰਨ ਦੀ ਲੋੜ ਪੈਣ ਉੱਤੇ ਵੀ ਹੈਂਡਲ ਵੈਧ ਰਹਿੰਦਾ ਹੈ।
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // ਦੋ `Rc<Cell>` ਲਾਕਲ ਵੇਰੀਏਬਲ ਇਸ future ਨੂੰ `!Send` ਬਣਾਉਂਦੇ ਹਨ; ਦੋਵੇਂ ਸਿਰਫ਼
      // ਵਰਕਰ ਕੋਰ 'ਤੇ ਬਣਾਏ ਅਤੇ ਵਰਤੇ ਜਾਂਦੇ ਹਨ, ਕਾਲਰ ਥ੍ਰੈਡ 'ਤੇ ਕਦੇ ਨਹੀਂ।
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // ਟੁੱਕੇ ਹੋਏ ਵਰਕਰ ਥ੍ਰੈਡ ਨੂੰ ਆਜ਼ਾਦ ਕਰੋ, ਤਾਂ ਜੋ ਉਸਦਾ ਲੂਪ ਸਟਾਪ ਫਲੈਗ ਦੇਖੇ।
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// ਕਵਾਡ੍ਰੈਟਿਕ ਰੈਂਡਮ ਚੋਣ ਨਾਲ ਸਿਮੂਲੇਟਡ ਸੋਕਟ ਵੰਡੋ, ਅਤੇ ਲੋਡ ਰੀਲੀਜ਼ ਦੀ ਜਾਂਚ ਕਰੋ।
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

  // ਕੋਰ 0 ਅਕਸੇਪਟਰ ਵਜੋਂ: ਹਰ ਸੋਕੇਟ ਕਵਾਡ੍ਰੈਟਿਕ ਰੈਂਡਮ
  // ਪਾਲਸੀ ਦੁਆਰਾ ਚੁਣਿਆ ਜਾਂਦਾ ਹੈ, ਅਤੇ ਟਾਰਗੇਟ ਕੋਰ ਦੇ ਦਿਸ਼ਾ-ਬੱਧ ਰਿੰਗ ਰਾਹੀਂ ਮੁੱਵੇ ਜਾਂਦਾ ਹੈ।
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // ਹਰ ਪੋਰਟ ਆਪਣੇ ਕੋਰ ਲਈ ਭੇਜੇ ਸੋਕਟ ਖਾਲੀ ਕਰਦਾ ਹੈ।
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

  // ਅਪਣੇ ਕੀਤੇ ਸੋਕਟ ਛੱਡਣ ਨਾਲ ਸਾਰੇ ਗਾਰਡ ਰੀਲੀਜ਼ ਹੁੰਦੇ ਹਨ, ਅਤੇ ਲੋਡ ਟੇਬਲ ਜ਼ੀਰੋ ਹੋ ਜਾਂਦਾ ਹੈ।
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

## ਡਿਜ਼ਾਈਨ ਪਿਛੋਕੜ

ਕ੍ਰੋ-ਕੋਰ ਕਮਿਊਨਿਕੇਸ਼ਨ ਦੀਆਂ ਦੋ ਆਮ ਰਣਨੀਤੀਆਂ ਹਨ: ਇੱਕ ਗਲੋਬਲ ਕੀਊ ਸਾਂਝੀ ਕਰਨੀ, ਜਾਂ ਹਰ ਕੋਰ ਜੋੜੇ ਲਈ ਅਡ਼ਿਲ ਚੈਨਲ ਬਣਾਉਣੀ। ਸਾਂਝੀ ਕੀਊ ਨੂੰ ਗਲੋਬਲ ਸਿੰਕ੍ਰੋਨਾਈਜ਼ੇਸ਼ਨ ਚਾਹੀਦੀ ਹੈ, ਜਿੰਨੇ ਜ਼ਿਆਦਾ ਕੋਰ ਉੱਤੇ ਉੱਤਣ ਔਰ ਜ਼ਿਆਦਾ ਹੁੰਦੇ ਹਨ; ਅਡ਼ਿਲ ਚੈਨਲ ਉੱਤਣ ਨੂੰ ਇੱਕ ਜੋੜੇ ਦੇ ਵਿਚਕਾਰ ਸੀਮਿਤ ਕਰਦੇ ਹਨ, ਪਰ `core_cnt²` ਰਿੰਗਾਂ ਦੇ ਸਲਾਟ ਮੈਮੋਰੀ ਅਸਲ ਕਮਿਊਨਿਕੇਸ਼ਨ ਟ੍ਰੈਫਿਕ ਤੋਂ ਬਹੁਤ ਜ਼ਿਆਦਾ ਹੋ ਸਕਦੀ ਹੈ। `hio_mesh` ਅਡ਼ਿਲ ਚੈਨਲਾਂ ਦਾ ਲਾਕ-ਫ੍ਰੀ ਗੁਣ ਰੱਖਦਾ ਹੈ, ਅਤੇ ਸਲਾਟ ਅਲੋਕੇਸ਼ਨ ਨੂੰ ਪਹਿਲੇ ਲਿਖਣ ਤੱਕ ਮੁਕੜਦਾ ਹੈ: ਫਿਕਸਡ ਕਸਟ ਸਿਰਫ਼ `core_cnt²` ਰਿੰਗ ਹੈਡਰ ਅਤੇ `core_cnt` ਵੇਕ ਗੇਟ ਹਨ, ਅਸਲ ਕਸਟ ਐਕਟਿਵ ਡਾਇਰੈਕਸ਼ਨਲ ਜੋੜਿਆਂ ਨਾਲ ਵਧਦਾ ਹੈ। ਆਈਡਲ ਕੋਰ ਜੋੜੇ ਨਾ ਸਲਾਟ ਅਲੋਕੇਟ ਕਰਦੇ ਹਨ, ਨਾ ਕੈਸ਼-ਲਾਈਨ ਉੱਤਣ ਪੈਦਾ ਕਰਦੇ ਹਨ।

ਸਲੀਪ ਐੱਜ ਦਾ ਡਿਜ਼ਾਈਨ ਦੋਵਾਂ ਪੱਖਾਂ ਦੀ ਅਸਮਮਿਤੀ ਕਸਟ ਲਈ ਹੈ। ਪ੍ਰੋਡਿਊਸਰ ਹਰ ਸੰਦੇਸ਼ 'ਤੇ ਸਿਰਫ਼ ਇੱਕ `light_barrier` ਅਤੇ ਇੱਕ ਸਥਿਤੀ ਰੀਡ ਕਰਦਾ ਹੈ, `CORE_RUNNING` ਜਾਂ `CORE_NOTIFIED` ਟਾਰਗੇਟ ਸਿਸਟਮ ਕਾਲ ਨਹੀਂ ਚਲਾਉਂਦੇ; ਕੰਯੂਮਰ ਹਰ ਟੁੱਕਣ 'ਤੇ ਸਿਰਫ਼ ਇੱਕ `heavy_barrier` ਕਰਦਾ ਹੈ, ਅਤੇ ਸਲੀਪ ਸਥਿਤੀ ਵਿੱਚ ਦਾਖਲ ਹੋਣ ਤੋਂ ਬਾਅਦ ਕੀਊ ਰੀ-ਚੈੱਕ ਨਾਲ ਲਾਓ ਹੋਏ ਵੇਕਅੱਪ ਐਂਡੋ ਦੇਖਥੇਰੀ ਕਰਦਾ ਹੈ। ਸਿਰਫ਼ `CORE_SLEEPING` ਤੋਂ `CORE_PENDING` ਤੱਕ ਕਲੇਮ ਕਰਨ ਵਾਲਾ ਪ੍ਰੋਡਿਊਸਰ ਬੈਕਐਂਡ ਵੇਕਅੱਪ ਕਾਲ ਕਰਦਾ ਹੈ, ਬੈਕਐਂਡ ਆਵੇਜ਼ ਕਰਨ ਤੋਂ ਬਾਅਦ `CORE_NOTIFIED` ਪਬਲਿਸ਼ ਹੁੰਦਾ ਹੈ; ਫੇਲ੍ਹ ਹੋਣ 'ਤੇ `CORE_SLEEPING` ਵਿੱਚ ਵਾਪਸ ਹੁੰਦਾ ਹੈ, ਬਾਅਦ ਦੇ ਪ੍ਰੋਡਿਊਸਰਾਂ ਦੀ ਨੋਟੀਫਿਕੇਸ਼ਨ ਇਹ ਵੇਕਅੱਪ ਮੁੜ ਸ਼ੁਰੂ ਕਰੇਗੀ। `CORE_PENDING` ਵਿੱਚ ਚੱਲ ਰਹੇ ਕਲੇਮ 'ਤੇ ਟੱਕਰ ਖਾਣ ਵਾਲਾ ਪ੍ਰੋਡਿਊਸਰ ਉਸਦੇ ਸੇਟਲ ਹੋਣ ਦੀ ਉਡੀਕ ਕਰਦਾ ਹੈ, ਇਸ ਲਈ "ਕਲੇਮ ਕੀਤਾ ਪਰ ਕਦੇ ਡੈਲੀਵਰ ਨਹੀਂ ਹੋਇਆ" ਨੂੰ ਨੋਟੀਫਾਈਡ ਮੰਨਣ ਵਾਲੀ ਐੱਜ ਨਹੀਂ ਹੁੰਦੀ। ਗੇਟ ਹਰ ਕੋਰ ਲਈ ਅਡ਼ਿਲ ਕੈਸ਼-ਲਾਈਨ ਖੰਡ ਰੱਖਦੇ ਹਨ, ਇੱਕ ਪ੍ਰੋਡਿਊਸਰ ਦੀ ਨੋਟੀਫਿਕੇਸ਼ਨ ਆਦਰਸ਼ ਕੋਰਾਂ ਦੀ ਸਲੀਪ ਸਥਿਤੀ ਨੂੰ ਇਨਵੈਲਿਡ ਨਹੀਂ ਕਰਦੀ।

ਸਾਕੇਟ ਪਲੇਸਮੈਂਟ ਕੁਆਡਰੇਟਿਕ ਰੈਂਡਮ ਸਿਲੈਕਸ਼ਨ ਵਰਤਦਾ ਹੈ: ਹਰ ਵਾਰ ਸਿਰਫ਼ ਦੋ ਕੋਰਾਂ ਦੇ ਲਕਸ਼ ਕਾਊਂਟ ਪੜ੍ਹੇ ਜਾਂਦੇ ਹਨ ਅਤੇ ਹਲਕਾ ਵਾਲਾ ਚੁਣਿਆ ਜਾਂਦਾ ਹੈ, ਗਲੋਬਲ ਲਾਕ ਨਹੀਂ ਚਾਹੀਦੀ, ਨਾ ਸਾਰੇ ਕੋਰਾਂ ਦਾ ਏਟਮਿਕ ਸਨੈਪਸ਼ਾਟ। `CoreLoadTable` ਦੇ ਕਾਊਂਟਰ ਇੱਕ-ਦੂਜੇ ਤੋਂ ਅਲੱਗ ਹਨ, ਸਿਲੈਕਸ਼ਨ ਨਤੀਜਾ ਸਿਰਫ਼ ਪਲੇਸਮੈਂਟ ਹਿੰਤ ਹੈ ਸਿੰਕ੍ਰੋਨਾਈਜ਼ੇਸ਼ਨ ਪੋਆਂਟ ਨਹੀਂ; ਅਸਲ ਸਹੀਤਾ `OwnedConnGuard` ਦੁਆਰਾ ਪੱਕੀ ਕੀਤੀ ਜਾਂਦੀ ਹੈ, ਰਿੰਗ ਫੁੱਲ, ਕੈਂਸਲ ਅਤੇ ਕਲੋਜ਼ ਸਾਰੇ ਐਨਵੈਲਪ ਡਿਸਟ੍ਰਕਟਸ਼ਨ 'ਤੇ ਧਿਆਨ ਨਾਲ ਇੱਕ ਵਾਰ ਚੁੱਕਣਾ ਰੋਲਬੈਕ ਕਰਦੇ ਹਨ। ਸਿਲੈਕਟਰ ਸਟੇਟ ਪੋਰਟ ਨਾਲ ਅਪਣੇ ਕੋਰ 'ਤੇ ਰਹਿੰਦਾ ਹੈ, `PowerOfTwo` ਅਤੇ `RoundRobin` ਕੋਂਸਟੈਂਟ-ਟਾਈਮ ਹਨ, `LeastLoaded` ਲੀਨੀਅਰ ਸਕੈਨ ਹੈ।
