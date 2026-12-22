# hio_queue

hio ਰਣਟਾਈਮ ਦੇ ਲਾਕ-ਮੁਕਤ ਕਿਊ ਅਤੇ ਕ੍ਰਾਸ-ਪ੍ਰਕਿਰਿਆ ਸਾਂਝੀ ਮੈਮੋਰੀ ਕੰਪੋਨੈਂਟ। ਇਹ ਬਾਊਂਡਿਡ ਰਿੰਗ, ਕੈਪੈਸਿਟੀ 1 ਹੈਂਡਆਫ਼, ਅਨਬਾਊਂਡਿਡ ਸੈਗਮੈਂਟਡ ਕਿਊ, ਅਤੇ ਸਾਂਝੀ ਮੈਮੋਰੀ ਮੈਪਿੰਗ ਉੱਤੇ ਰਿੰਗ ਅਤੇ ਪੇਜਡ ਸਲੈਬ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। ਵੇਕਅੱਪ ਪਾਸੇ ਤਿੰਨ-ਅਵਸਥਾ ਫਲੈਗ, ਟੋਪੋਲੋਜੀ-ਅਹਿਸਾਸਕਾਰ ਬੈਕਓਫ਼, ਪ੍ਰਕਿਰਿਆ-ਅੰਦਰੀ ਆਦਰਸ਼ ਉਡੀਕ, ਅਤੇ ਕ੍ਰਾਸ-ਪ੍ਰਕਿਰਿਆ futex ਅਤੇ wait-on-address ਡਰਾਈਵਰ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

ਕਿਊ ਆਪ ਅੰਡੇਟਾਮਿਕ ਆਪਰੇਸ਼ਨ ਹੀ ਵਰਤਦੇ ਹਨ; ਪਾਰਕ ਅਤੇ ਵੇਕਅੱਪ ਪਲੈਟਫਾਰਮ ਸਿਸਟਮ ਕਾਲ ਰਾਹੀਂ ਹੁੰਦੇ ਹਨ, ਜਿੱਥੇ ਆਦਰਸ਼ ਉਡੀਕ ਪ੍ਰਾਇਮਰਿਟੀ ਨਾ ਹੋਵੇ ਉੱਥੇ ਪ੍ਰਕਿਰਿਆ-ਅੰਦਰੀ ਕੰਡੀਸ਼ਨ ਫਾਰੀਅੰਟ ਬਕੇਟ ਟੇਬਲ ਉੱਤੇ ਪੈਦਾ ਹੁੰਦਾ ਹੈ। ਪ੍ਰਕਿਰਿਆ-ਅੰਦਰੀ ਰਿੰਗ, ਸਿੰਗਲ-ਸਲਾਟ ਅਤੇ ਸੈਗਮੈਂਟਡ ਕਿਊ ਸਾਰੇ `RawQueue` ਇੰਟਰਫੇਸ ਤੇ ਆਉਂਦੇ ਹਨ, ਸੀਲੈਕਟਰ ਅਤੇ ਉਡੀਕ ਲੋਜਿਕ ਨੂੰ ਖਾਸ ਕਿਊ ਕਿਸਮ ਦੀ ਓਂਕਿਅ ਨਹੀਂ ਲੱਗਦੀ।

## ਪ੍ਰਗਤੀ ਮੁਲਾਂਕਣ

${ ./bench.md }

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਕੈਸ਼ ਲਾਈਨ ਵੱਖਰਤਾ: `CachePad` ਟਾਰਗਟ ਆਰਕੀਟੈਕਚਰ ਦੀ ਕੈਸ਼ ਲਾਈਨ ਅਨੁਸਾਰ align ਕਰਦਾ ਹੈ (x86_64, aarch64, arm64ec, powerpc64 ਲਈ 128 ਬਾਈਟ), ਪ੍ਰੋਡਿਊਸਰ ਅਤੇ ਕਨਸ਼ੂਮਰ ਕਰਸਰ ਵੱਖ-ਵੱਖ ਲਾਈਨਾਂ ਉੱਤੇ ਰਹਿੰਦੇ ਹਨ, ਪਸਊਡੋ-ਸ਼ੇਅਰਿੰਗ ਤੋਂ ਬਚਾਅ ਕਰਦੇ ਹਨ।
- ਬਾਊਂਡਿਡ ਰਿੰਗ: `SpscRing`, `MpscRing`, `MpmcRing` ਦੇ ਸਲਾਟ ਆਰੇ ਆਡੀਕਲ ਕੈਪੈਸਿਟੀ ਅਨੁਸਾਰ ਵਿਵਸਥਿਤ ਹੁੰਦੇ ਹਨ, ਟਿਕੇਟ ਨੰਬਰ ਹਰ ਚੱਕਰ ਵਿੱਚ ਅਣਵਰਤੇ ਆਖਰੀ ਸਥਾਨਾਂ ਨੂੰ ਛੱਡ ਜਾਂਦੇ ਹਨ, ਪ੍ਰੋਡਿਊਸਰ ਫਾਸਟ ਪਾਥ ਉੱਤੇ ਕਨਸ਼ੂਮਰ ਕਰਸਰ ਨਹੀਂ ਪੜ੍ਹਦਾ। `SpscRing` ਅਤੇ `LazySpscRing` ਬੈਚ push ਅਤੇ pop ਸਹਿਣ ਕਰਦੇ ਹਨ, `MpscRing` ਬੈਚ pop ਸਹਿਣ ਕਰਦਾ ਹੈ; `LazySpscRing` ਪਹਿਲੀ ਲਿਖਾਈ ਤੋਂ ਪਹਿਲਾਂ ਸਲਾਟ ਮੈਮੋਰੀ ਨਹੀਂ ਵੰਡਦਾ।
- ਸਿੰਗਲ-ਸਲਾਟ ਹੈਂਡਆਫ਼: `OneSpsc` ਸਿੰਗਲ ਸਲਾਟ ਅਤੇ ਅਟੋਮਿਕ ਸਟੇਟ ਵਰਡ ਵਰਤਦਾ ਹੈ, `OneMpsc`, `OneMpmc` ਦੁਹਰਾ ਸਲਾਟ ਅਤੇ ਟਿਕੇਟ ਨੰਬਰ ਵਰਤਦੇ ਹਨ; ਆਡੀਕਲ ਕੈਪੈਸਿਟੀ ਫਿਕਸਡ 1 ਹੈ, ਸਟੋਰੇਜ਼ ਆਨਲਾਈਨ ਹੈ, ਹੀਪ ਮੈਮੋਰੀ ਨਹੀਂ ਵੰਡੀ ਜਾਂਦੀ।
- ਸੈਗਮੈਂਟਡ ਕਿਊ: `SpscSeg`, `MpscSeg`, `MpmcSeg` ਦੀ ਕੈਪੈਸਿਟੀ ਦੀ ਕੋਈ ਸੀਮਾ ਨਹੀਂ ਹੈ, ਮੇਸੇਜ਼ ਬਲਾਕਾਂ ਵਿੱਚ ਆਯੋਜਿਤ ਹੁੰਦੇ ਹਨ, ਪੜ੍ਹੇ ਜਾਏ ਬਲਾਕ ਸਟੈਂਡਬਾਅ ਪੂਲ ਵਿੱਚ ਜਾਂਦੇ ਹਨ, ਸਥਿਰ ਅਵਸਥਾ ਵਿੱਚ ਅਲਾਕੇਟਰ ਦੀ ਦੁਹਰੀ ਕਾਲ ਨਹੀਂ ਹੁੰਦੀ।

  ਬਲਾਕ ਵਿੱਚ ਹਰ ਸਲਾਟ ਉੱਤੇ `WRITE`, `READ`, `DESTROY` ਸਟੇਟ ਹੁੰਦਾ ਹੈ, ਆਖਰੀ ਰੀਡਰ ਪੂਰਾ ਬਲਾਕ ਰੀਸਾਈਕਲ ਕਰਦਾ ਹੈ।

  ਪ੍ਰੋਡਿਊਸਰ CAS ਨਾਲ ਟਿਕੇਟ ਨੰਬਰ ਲੈਂਦਾ ਹੈ; ਬਲਾਕ ਵਿੱਚ ਆਖਰੀ ਉਪਲਬਧ ਸਲਾਟ ਲੈਣ ਵਾਲਾ ਪ੍ਰੋਡਿਊਸਰ ਮੁੱਲ ਲਿਖਣ ਤੋਂ ਪਹਿਲਾਂ ਅਗਲਾ ਬਲਾਕ ਲਗਾਉਂਦਾ ਹੈ, ਇਸ ਲਈ ਕਨਸ਼ੂਮਰ ਅਗਲਾ ਬਲਾਕ ਲੱਭਦੇ ਸਮੇਂ ਵਾਪਸ ਲਏ ਜਾਏ ਬਲਾਕ ਉੱਤੇ ਨਹੀਂ ਜਾਂਦਾ।

  `MpscSeg` ਦੇ ਕਨਸ਼ੂਮਰ ਸਿਰਫ਼ ਪ੍ਰਕਾਸ਼ਿਤ ਸਲਾਟ ਹੀ ਪੜ੍ਹਦੇ ਹਨ; `MpmcSeg` ਦੇ ਕਨਸ਼ੂਮਰ ਪਹਿਲਾਂ ਟਿਕੇਟ ਨੰਬਰ ਲੈਂਦੇ ਹਨ, ਫਿਰ ਉਹ ਪ੍ਰੋਡਿਊਸਰ ਦੁਆਰਾ ਮੁੱਲ ਲਿਖੇ ਜਾਣ ਦੀ ਉਡੀਕ ਕਰਦੇ ਹਨ।

  ਅਨਬਾਊਂਡਿਡ MPMC ਵਿੱਚ ਪ੍ਰੋਡਿਊਸਰ ਥ੍ਰੈਡ ਅਨੁਸਾਰ ਫਾਰਸੇ ਵਾਲਾ `MpmcShardSeg` ਵੀ ਹੈ: ਹਰ ਲੇਨ ਇੱਕ ਸੁਤੰਤਰ ਸੈਗਮੈਂਟਡ ਕਿਊ ਹੈ, ਹਰ ਇੱਕ ਆਪਣਾ ਪੂਰਾ ਰੀਕਲਰੈਸ਼ਨ ਪ੍ਰੋਟੋਕੋਲ ਰੱਖਦਾ ਹੈ, ਪ੍ਰੋਡਿਊਸਰ ਅਤੇ ਕਨਸ਼ੂਮਰ ਹੁਣ ਇੱਕੋ ਟਿਕੇਟ ਲਾਈਨ ਲਈ ਮੁਕਾਬਲਾ ਨਹੀਂ ਕਰਦੇ, ਕਨਸ਼ੂਮਰ `used` ਬਿਟਮੈਪ ਅਨੁਸਾਰ ਸਿਰਫ਼ ਵਰਤੇ ਗਏ ਲੇਨਾਂ ਨੂੰ ਸਕੈਨ ਕਰਦਾ ਹੈ।

  ਲੇਨਾਂ ਲੋੜ ਮਤਾਂ ਲਗਦੀਆਂ ਹਨ, ਹਰ ਇੱਕ ਥੋੜ੍ਹੇ ਸਟੈਂਡਬਾਅ ਬਲਾਕ ਹੀ ਕੈਸ਼ ਕਰਦੀ ਹੈ; ਅਣਵਰਤੇ ਲੇਨਾਂ ਉੱਤੇ ਮੇਸੇਜ਼ ਬਲਾਕ ਨਹੀਂ ਵੰਡੇ ਜਾਂਦੇ।
- ਵੇਕਅੱਪ ਫਲੈਗ: `AwakeFlag` `IDLE`, `NOTIFIED`, `AWAKE` ਤਿੰਨ ਅਵਸਥਾਵਾਂ ਰੱਖਦਾ ਹੈ; `mark_notified` ਜਦੋਂ ਟਾਰਗਟ ਪਹਿਲਾਂ ਹੀ ਜਾਗਿਆ ਹੋਵੇ ਤਾਂ ਸਿੱਧਾ ਵਾਪਸ ਕਰਦਾ ਹੈ, ਜਦੋਂ ਕਿਸੇ ਦੂਜੇ ਦਾ ਵੇਕਅੱਪ ਅਜੇ ਚੱਲ ਰਿਹਾ ਹੋਵੇ ਤਾਂ ਪਹਿਲਾਂ ਕਲੇਮ ਪੱਕਣ ਦੀ ਉਡੀਕ ਕਰਦਾ ਹੈ, ਰੱਦ ਕਰਨ 'ਤੇ ਮੌਲੀ ਕਲੇਮ ਅਤੇ ਸਿਸਟਮ ਕਾਲ ਸ਼ੁਰੂ ਕਰਦਾ ਹੈ, `reset_to_idle` ਆਰਾਮ ਤੋਂ ਮੁਕਾਬਲੇ ਵਿੱਚ ਵੇਕਅੱਪ ਵਾਪਸ ਕਰਦਾ ਹੈ, ਵੇਕਅੱਪ ਖੁਪਹਿੰਦੇ ਤੋਂ ਬਚਾਅ ਕਰਦਾ ਹੈ।
- ਸੰਯੁਕਤ ਸਲੀਪ ਗੇਟ: `SleepGate` ਗੇਟਿੰਗ ਸਟੇਟ, ਕੈਸ਼ ਲਾਈਨ ਪੈਡਿੰਗ ਅਤੇ `light_barrier` / `heavy_barrier` ਜੋੜੇ ਇੱਕੋ ਥਾਂ ਰੱਖਦਾ ਹੈ, ਸੀਲੈਕਟਰ, ਰਣਟਾਈਮ ਕੋਰ ਅਤੇ UI ਲੂਪ ਸਾਂਝੇ ਵਰਤਦੇ ਹਨ। ਅਵਸਥਾਵਾਂ `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: ਕਲੇਮ ਤੋਂ ਬਾਅਦ ਪਹਿਲਾਂ `PENDING` ਤੇ ਰੁਕਦਾ ਹੈ, ਵੇਕਅੱਪ ਸਫਲ ਹੋਣ 'ਤੇ ਹੀ `SIGNALED` ਕਰਦਾ ਹੈ, ਨਾਕਾਮ 'ਤੇ `ARMED` ਉੱਤੇ ਵਾਪਸ, ਇਸ ਲਈ ਚੱਲ ਰਹੇ ਕਲੇਮ ਨੂੰ ਦੇਖਣ ਵਾਲਾ ਵਿਅਕਤੀ ਉਸਦਾ ਪੱਕਣਾ ਉਡੀਕਦਾ ਹੈ, ਪਹੁੰਚੇ ਨਹੀਂ ਵਾਲੇ ਵੇਕਅੱਪ ਨੂੰ ਸੂਚਿਤ ਮੰਨ ਕੇ ਛੱਡਦਾ ਨਹੀਂ। `AwakeFlag` ਵੇਕਅੱਪ ਨਾਕਾਮ ਹੋਣ 'ਤੇ `NOTIFIED` ਬਿਟ ਕੱਢ ਲੈਂਦਾ ਹੈ, ਰੀ-ਤਰਸ਼ ਵਿੱਚ ਆਪਣੇ ਪਿਛਲੇ ਚਿੰਨ੍ਹ ਨਾਲ ਰੁਕਣਾ ਨਹੀਂ।
- ਇੱਕ-ਜਰੀ ਹੈਂਡਆਫ਼: `oneshot` ਇੱਕ `fetch_or` ਨਾਲ ਮੁੱਲ ਅਤੇ ਵੇਕਅੱਪ ਪ੍ਰਕਾਸ਼ਿਤ ਕਰਦਾ ਹੈ, ਰਿਸੀਵਰ ਇੱਕ ਪੜ੍ਹਾਈ ਵਿੱਚ ਲੈ ਲੈਂਦਾ ਹੈ; ਅਸੰਕ੍ਰਿਤ waker ਆਨਲਾਈਨ ਰੱਖਿਆ ਜਾਂਦਾ ਹੈ, ਦੁਹਰੀ ਪੋਲਿੰਗ ਦੁਹਰੀ ਕਲੋਨ ਨਹੀਂ ਕਰਦੀ, ਅਸੰਕ੍ਰਿਤ ਪੋਲਿੰਗ, ਨਾਨ-ਬਲਾਕਿੰਗ ਰਿਸਿਪਸ਼ਨ, ਰਿਸੀਵਰ ਰੱਦ ਕਰਨ ਅਤੇ drop-ਅਧਾਰਿਤ ਬੰਦ ਕਰਨ ਦੀ ਸਮਰਥਾ ਹੈ।
- ਬੈਕਓਫ਼ ਅਤੇ ਪਾਰਕ: `Backoff` ਅਤੇ `BackoffCfg` ਸਪਿਨ, ਯੀਅਲਡ ਦੋ ਪੱਥਰ ਬਜਟ ਅਨੁਸਾਰ ਅੱਗੇ ਵਧਦੇ ਹਨ, ਡਿਫ਼ੌਲਟ ਮੁੱਲ ਆਰਕੀਟੈਕਚਰ ਅਤੇ ਉਪਲਬਧ CPU ਸੰਖਿਆ ਅਨੁਸਾਰ ਚੁਣੇ ਜਾਂਦੇ ਹਨ, `set_cfg` ਗਲੋਬਲ ਕਨਫੀਗ ਓਵਰਰਾਈਡ ਕਰ ਸਕਦਾ ਹੈ। `park` ਮੋਡਿਊਲ ਪ੍ਰਕਿਰਿਆ-ਅੰਦਰੀ `wait`, `wait_timeout`, `wake_one`, `wake_all` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, ਅਤੇ ਜੋੜੇ ਐਸਾਮੈਟ੍ਰਿਕ ਬਾਰੀਅਰ ਵਾਲਾ `Doorbell` ਵੀ।
- ਕਸ ਕੁਊ ਇੰਟਰਫੇਸ: `RawQueue` push, pop, ਲੰਬਾਈ ਅਤੇ ਕੈਪੈਸਿਟੀ ਪੁੱਛਗਿਛੀ ਨੂੰ ਇਕਾਗਰ ਕਰਦਾ ਹੈ; `RawSelectQueue` `try_select` ਨਾਲ ਟੋਕਨ ਲੈਂਦਾ ਹੈ, `read_token` ਨਾਲ ਤੱਤ ਹਰਕਤ ਕਰਦਾ ਹੈ, MPMC ਅੰਸ਼ਕਰਣ select ਪੜਾਅ ਵਿੱਚ ਸਲਾਟ ਰੱਖਦਾ ਹੈ।
- ਸਾਂਝੀ ਮੈਮੋਰੀ ਹੈੱਡ ਦਾ ਲੇਆਉਟ ਫਿੰਗਰਪ੍ਰਿੰਟ ਲੋਕਲ FNV-1a ਨਾਲ ਗਣਨਾ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਸਾਂਝੇ ਰਿੰਗ ਅਤੇ ਸਲੈਬ ਹੈਸ਼ ਲਾਇਬ੍ਰੇਰੀ ਨਹੀਂ ਵਰਤਦੇ; `ihash` ਸਿਰਫ਼ Windows ਨਾਮਿਤ ਸਿਗਨੈਲ ਵੇਟਿੰਗ ਟੇਬਲ ਕੈਸ਼ ਲਈ ਵਰਤਿਆ ਜਾਂਦਾ ਹੈ।
- ਕ੍ਰਾਸ-ਪ੍ਰਕਿਰਿਆ ਉਡੀਕ: `OsSharedPark` [hio_trait](https://atomgit.com/anydb/hio-core/blob/main/trait/src/shm.rs) ਦਾ `SharedPark` ਅਮਲ ਕਰਦਾ ਹੈ, macOS `os_sync_wait_on_address` ਵਰਤਦਾ ਹੈ, Linux `FUTEX_WAIT_BITSET` ਅਤੇ ਮੋਨੋਟੋਨਿਕ ਕਲਾਕ ਡੈਡਲਾਈਨ ਵਰਤਦਾ ਹੈ। `ShmParkTable` ਅਤੇ `ShmParkCtx` ਉਡੀਕ ਗਿਣਤੀ ਟੇਬਲ ਨੂੰ ਸਾਂਝੀ ਮੈਪਿੰਗ ਵਿੱਚ ਰੱਖਦੇ ਹਨ, ਅਤੇ ਮੈਪਿੰਗ ਬੇਸ ਆਦਰਸ਼ ਅਨੁਸਾਰ ਓਫ਼ਸੈਟ ਤਬਦੀਲ ਕਰਦੇ ਹਨ।
- ਸਾਂਝੀ ਮੈਮੋਰੀ ਰਿੰਗ ਅਤੇ ਸਲੈਬ: `ShmSpscRing`, `ShmMpscRing` ਅੰਦਰੂਨੀ ਪੋਇੰਟਰਾਂ ਨੂੰ ਮੈਪਿੰਗ ਬੇਸ ਆਦਰਸ਼ ਸੰਬੰਧਿਤ ਬਾਈਟ ਓਫ਼ਸੈਟ ਵਜੋਂ ਦਰਸਾਉਂਦੇ ਹਨ, ਵੱਖ-ਵੱਖ ਪ੍ਰਕਿਰਿਆਵਾਂ ਦੇ ਵੱਖ-ਵੱਖ ਵਿਰਚੁਅਲ ਆਦਰਸ਼ਾਂ ਉੱਤੇ attach ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ; `ShmPagedSlab` ਫਿਕਸਡ ਪੇਜ, ਬਿਟਮੈਪ ਅਤੇ ਜੈਨਰੇਸ਼ਨ seqlock ਨਾਲ ਸਨਾਪਸ਼ਟ ਰਿਡਿੰਗ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

## ਫੀਚਰ ਗੇਟਿੰਗ

- `default`: `std` ਅਤੇ `shm` ਦੋਵੇਂ ਚਾਲੂ।
- `std`: `hio_trait/std`, `thiserror?/std`, `libc` ਅਤੇ (ਸਿਰਫ਼ Windows ਟਾਰਗਟ ਲਈ) `ihash` ਚਾਲੂ ਕਰਦਾ ਹੈ। ਪ੍ਰਕਿਰਿਆ-ਅੰਦਰੀ ਆਦਰਸ਼ ਉਡੀਕ ਅਤੇ ਡੋਰਬੈੱਲ (`park`, `Doorbell`, `OsSharedPark`), `oneshot` ਇੱਕ-ਜਰੀ ਹੈਂਡਆਫ਼, `ShmError` ਤੋਂ `std::io::Error` ਵਰਗਣ, ਅਤੇ CPU ਸੰਖਿਆ ਅਨੁਸਾਰ ਬੈਕਓਫ਼ ਕਨਫੀਗ ਖੋਜ ਨਵੀਂ ਸ਼ਾਮਲ ਕੀਤੀ; Windows ਦੇ ਨਾਮਿਤ ਸਿਗਨੈਲ ਵੇਟਿੰਗ ਟੇਬਲ `ihash` ਵਰਤਦੇ ਹਨ।
- `shm`:`thiserror` ਨੂੰ ਸ਼ਾਮਲ ਕਰੋ। ਨਵੇਂ `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmSlabHdr` ਅਤੇ `TAG_LIVE` / `TAG_RETIRED` / `SHM_GEN_MAX` ਜੋੜੋ।
- `spin-stats`:ਸੰਬੰਧਿਤ ਢੰਗ ਨਾਲ `std` ਵੀ ਚਾਲੂ ਕਰੋ। ਥ੍ਰੈੱਡ-ਲੋਕਲ ਪਰਹੇਜ਼ ਅਤੇ inflight ਪੜ੍ਹ-ਗਿਣਤੀਆਂ (`spin_stat::Stats`, `take` ਅਤੇ `record_*`) ਜੋੜੋ, ਤਾਂ ਜੋ ਮਾਪਣ ਵਾਲੇ ਯੰਤਰ ਉਡੀਕ ਨੂੰ ਥ੍ਰੈੱਡ ਨਾਲ ਜੋੜ ਸਕਣ; ਚੋਣਕਾਰ ਗਿਣਤੀਆਂ `hio_chan::spin_stat` ਵਿੱਚ ਹਨ। ਡਿਫ਼ੌਲਟ 'ਤੇ ਬੰਦ ਹੈ, ਚਾਲੂ ਕਰਨ 'ਤੇ ਹਰ ਕਦਮ ਦੇ ਪਰਹੇਜ਼ ਵਿੱਚ ਕੁਝ ਹੋਰ ਨਿਰਦੇਸ਼ ਜੁੜਦੇ ਹਨ।

`std` (`--no-default-features`) ਬੰਦ ਕਰਨ 'ਤੇ ਸਾਰਾ ਪੈਕੇਜ `#![no_std]` + `alloc` ਨਾਲ ਕੰਪਾਈਲ ਹੁੰਦਾ ਹੈ: ਪ੍ਰੋਸੈਸ-ਅੰਦਰੂਨੀ ਰਿੰਗ, ਇੱਕ-ਸਲਾਟ ਕਤਾਰ, ਖੰਡਿਤ ਕਤਾਰ, `Backoff`, `AwakeFlag` ਅਤੇ `ShmParkTable`/`ShmParkCtx` ਅਜੇ ਵੀ ਵਰਤੋਯੋਗ ਹਨ; ਪਰਹੇਜ਼ ਦਾ ਯੀਲਡ ਪੜਾਅ `core::hint::spin_loop()` ਤੱਕ ਘਟ ਜਾਂਦਾ ਹੈ, ਅਤੇ ਬਾਰੀਅਰ ਸਿਰਫ਼ ਹਾਰਡਵੇਅਰ `fence` ਵਰਤਦਾ ਹੈ; `park`, `Doorbell`, `OsSharedPark` ਅਤੇ `std::io::Error` ਰੂਪਾਂਤਰਣ ਹਟਾ ਦਿੱਤੇ ਜਾਂਦੇ ਹਨ। `shm` ਨੂੰ ਵੀ ਬੰਦ ਕਰਨ 'ਤੇ ਸਾਂਝੀ ਮੈਮੋਰੀ ਰਿੰਗ, ਸਾਂਝੀ ਮੈਮੋਰੀ slab, `ShmError` ਅਤੇ `thiserror` ਨਿਰਭਰਤਾ ਵੀ ਹਟ ਜਾਂਦੀ ਹੈ; ਇਸ ਸਥਿਤੀ ਵਿੱਚ ਨਿਰਭਰਤਾ-ਵ੍ਰਿਖ ਵਿੱਚ `std`, `libc` ਅਤੇ `windows-sys` ਨਹੀਂ ਹੁੰਦੇ।

## ਫ਼ਾਈਲ-ਵਿਵਸਥਾ

ਕੇਵਲ ਬਾਹਰੀ ਤੌਰ 'ਤੇ ਪਾਥ ਰਾਹੀਂ ਹਵਾਲਾ ਦਿੱਤੇ ਜਾਣ ਵਾਲੇ ਕਾਰਜਾਨਵਯਾਂ ਵਿੱਚ ਹੀ `pub mod` ਰੱਖਿਆ ਜਾਂਦਾ ਹੈ (`backoff`, `barrier`, `park`, `spin_stat`); ਬਾਕੀ ਮੋਡਿਊਲ ਨਿੱਜੀ ਹਨ, ਅਤੇ ਸਾਰੇ ਜਨਤਕ ਆਈਟਮ ਕ੍ਰੇਟ ਦੀ ਜੜ੍ਹ ਤੋਂ ਸਮਤਲ ਢੰਗ ਨਾਲ ਆਊਟਪੋਰਟ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।

- `src/lib.rs`: ਮੋਡਿਊਲ ਘੋਸ਼ਣਾਵਾਂ, ਫੀਚਰ-ਗੇਟਿੰਗ ਅਤੇ ਜਨਤਕ ਆਊਟਪੋਰਟਿੰਗ।
- `src/raw.rs`: `RawQueue` ਅਤੇ `RawSelectQueue` trait।
- `src/pad.rs`: ਕੈਸ਼-ਲਾਈਨ ਅਲਾਈਨਮੈਂਟ ਲਈ `CachePad` ਪ੍ਰੀਟਿੰਗ।
- `src/lap.rs`: ਸੀਮਿਤ ਰਿੰਗ ਦੇ ਟਿਕਟ-ਨੰਬਰ ਗਣਨਾ ਅਤੇ ਸਲਾਟ ਮੈਪਿੰਗ।
- `src/heap.rs`: glibc ਹੇਠ ਹੀਪ-ਰੀਸਾਈਕਲਿੰਗ ਦੇ ਟ੍ਰਿਮ-ਬੈਚ ਨੂੰ ਘਟਾਉਣਾ, ਤਾਂ ਜੋ ਹਰ ਰਿਲੀਜ਼ 'ਤੇ `malloc_trim` ਚਾਲੂ ਨਾ ਹੋਵੇ।
- `src/shm_util.rs`: ਸਾਂਝੇ ਖੇਤਰ ਦਾ ਅਲਾਈਨਮੈਂਟ, ਲੇਆਉਟ ਗਣਨਾ ਅਤੇ ਬਾਰਡਰ-ਵੈਲੀਡੇਸ਼ਨ ਸਹਾਇਤਾ।
- `src/spsc_ring.rs`: ਸੀਮਿਤ SPSC ਰਿੰਗ ਅਤੇ ਲੇਜ਼ੀ-ਐਲੋਕੇਸ਼ਨ ਵੇਰੀਐਂਟ।
- `src/mpsc_ring.rs`: ਸੀਮਿਤ MPSC ਰਿੰਗ।
- `src/mpmc_ring.rs`: ਸੀਮਿਤ MPMC ਰਿੰਗ।
- `src/turn_ring.rs`: `MpscRing` ਅਤੇ `MpmcRing` ਦੋਵਾਂ ਵੱਲੋਂ ਸਾਂਝਾ ਟਿਕਟ-ਨੰਬਰ ਰਿੰਗ; ਅੰਦਰੂਨੀ ਕਿਸਮ, ਬਾਹਰ ਆਊਟਪੋਰਟ ਨਹੀਂ ਕੀਤੀ ਜਾਂਦੀ।
- `src/seg_spare.rs`: ਖੰਡਿਤ ਕਤਾਰ ਦਾ ਬੈਕਅੱਪ ਬਲਾਕ ਪੂਲ `SparePool` ਅਤੇ ਬਲਾਕ ਪ੍ਰੋਟੋਕੋਲ `SpareBlock`; ਅੰਦਰੂਨੀ ਕਿਸਮਾਂ।
- `src/one.rs`: ਕੈਪੈਸਿਟੀ 1 ਵਾਲੀਆਂ SPSC, MPSC, MPMC ਕਤਾਰਾਂ।
- `src/seg_spsc.rs`: ਅਸੀਮਿਤ SPSC ਖੰਡਿਤ ਕਤਾਰ।
- `src/seg_mpsc.rs`: ਅਸੀਮਿਤ MPSC ਖੰਡਿਤ ਕਤਾਰ, ਇੱਕੋ ਟਿਕਟ-ਨੰਬਰ ਚੇਨ, ਉਤਪਾਦਕਾਂ ਵਿਚਕਾਰ ਗਲੋਬਲ FIFO।
- `src/seg_shard.rs`: MPSC ਅਤੇ MPMC ਦੀਆਂ ਵੱਖ-ਵੱਖ ਕਤਾਰਾਂ ਵੱਲੋਂ ਸਾਂਝਾ ਲੇਨ-ਤੰਤਰ: ਥ੍ਰੈੱਡ-ਲੇਨ ਕੈਸ਼, ਇਨਰਸ਼ੀਅਲ ਇੰਸਟਾਲ ਟੇਬਲ, ਪਹਿਲੀ-ਇੰਸਟਾਲ ਮੁਕਾਬਲਾ, ਬੈਕਅੱਪ ਬਲਾਕ ਰੀਸਾਈਕਲਿੰਗ, ਬਿੱਟਮੈਪ ਸਕੈਨਿੰਗ ਅਤੇ ਵਿਨਾਸ਼ (`std` ਫੀਚਰ)।
- `src/seg_mpsc_shard.rs`: ਅਸੀਮਿਤ MPSC ਦਾ ਉਤਪਾਦਕ-ਥ੍ਰੈੱਡ ਅਨੁਸਾਰ ਵੰਡਿਆ ਵੇਰੀਐਂਟ; ਹਰ ਲੇਨ ਵਿੱਚ ਇੱਕ ਸੁਤੰਤਰ `MpscSeg`; ਇੱਕੋ ਥ੍ਰੈੱਡ ਅੰਦਰ FIFO, ਥ੍ਰੈੱਡਾਂ ਵਿਚਕਾਰ ਅਵਿਵਸਥਿਤ (`std` ਫੀਚਰ)।
- `src/seg_mpmc.rs`: ਅਸੀਮਿਤ MPMC ਖੰਡਿਤ ਕਤਾਰ, ਇੱਕੋ ਟਿਕਟ-ਨੰਬਰ ਚੇਨ, ਉਤਪਾਦਕਾਂ ਵਿਚਕਾਰ ਗਲੋਬਲ FIFO।
- `src/seg_mpmc_shard.rs`: ਅਸੀਮਿਤ MPMC ਦਾ ਉਤਪਾਦਕ-ਥ੍ਰੈੱਡ ਅਨੁਸਾਰ ਵੰਡਿਆ ਵੇਰੀਐਂਟ; ਹਰ ਲੇਨ ਵਿੱਚ ਇੱਕ ਸੁਤੰਤਰ `MpmcSeg`; ਕੰਜ਼ਿਊਮਰ ਸਾਰੀਆਂ ਲੇਨਾਂ ਸਕੈਨ ਕਰਦਾ ਹੈ; ਇੱਕੋ ਥ੍ਰੈੱਡ ਅੰਦਰ FIFO, ਥ੍ਰੈੱਡਾਂ ਵਿਚਕਾਰ ਅਵਿਵਸਥਿਤ (`std` ਫੀਚਰ)।
- `src/awake.rs`: ਤਿੰਨ-ਅਵਸਥਾ ਜਾਗ੍ਰਤੀ-ਫਲੈਗ।
- `src/sleep_gate.rs`: ਸਲੀਪ-ਗੇਟ `SleepGate`, ਜਿਸ ਵਿੱਚ ਰਾਹ-ਵਿੱਚ ਕਲੈਮ ਕੀਤੀ ਅਵਸਥਾ `PENDING` ਸ਼ਾਮਲ ਹੈ।
- `src/oneshot.rs`: ਇੱਕ-ਵਾਰ ਇੱਕ-ਮੁੱਲ ਹਸਤਾਂ-ਤਰ ਕਰਨਾ `OneshotTx`, `OneshotRx` ਅਤੇ `oneshot` (`std` ਫੀਚਰ)।
- `src/backoff.rs`: ਸਪਿਨ ਅਤੇ ਯੀਲਡ ਪਰਹੇਜ਼।
- `src/park.rs`: ਪ੍ਰੋਸੈਸ-ਅੰਦਰੂਨੀ ਐਡਰੈੱਸ-ਉਡੀਕ, ਜਾਗ੍ਰਤੀ ਅਤੇ ਡੋਰਬੈੱਲ (`std` ਫੀਚਰ)।
- `src/barrier.rs`: ਜਾਗ੍ਰਤੀ-ਸੀਮਾ ਲਈ ਮੈਮੋਰੀ-ਬਾਰੀਅਰ, ਚਾਰ ਸਮੂਹਾਂ ਵਿੱਚ ਵੰਡਿਆ।
  - ਅਸਮਮਿਤ ਜੋੜੇ: `light_barrier`, `heavy_barrier`, `light_barrier_free`। Linux 'ਤੇ expedited `membarrier` ਰਜਿਸਟਰ ਕਰਨ 'ਤੇ ਹੌਟ-ਪਾਥ ਵਿੱਚ ਕੋਈ ਹਾਰਡਵੇਅਰ ਬਾਰੀਅਰ ਨਹੀਂ; Windows 'ਤੇ `compiler_fence` ਅਤੇ ਕੋਲਡ-ਪਾਥ `FlushProcessWriteBuffers` ਵਰਤਿਆ ਜਾਂਦਾ ਹੈ; `light_barrier_free` ਦੱਸਦਾ ਹੈ ਕਿ ਸਥਾਨਕ ਹਲਕਾ ਅਰਧ-ਪਾਥ ਹਾਰਡਵੇਅਰ ਬਾਰੀਅਰ ਤੋਂ ਮੁਕਤ ਹੈ ਜਾਂ ਨਹੀਂ, ਤਾਂ ਜੋ ਕਾਲਰ ਦੋ ਪ੍ਰੋਟੋਕੋਲਾਂ ਵਿੱਚੋਂ ਪਾਥ ਚੁਣ ਸਕੇ।
  - ਸਮਮਿਤ SC: `sc_fence`, `sc_edge`, `sc_fence_after_rmw`।
  - RMW ਤੋਂ ਬਾਅਦ ਪ੍ਰੋਬਿੰਗ-ਸਹਾਇਤਾ: `light_probe_after_rmw_u8`, `sc_probe_after_rmw_u8`, `light_probe_u8`, `sc_probe_u8`।
  - ਪਾਰਕਿੰਗ-ਬਾਰੀਅਰ: `park_fence`।
- `src/park_shared.rs`: ਪ੍ਰੋਸੈਸਾਂ ਵਿਚਕਾਰ `SharedPark` ਡ੍ਰਾਈਵਰ (`std` ਫੀਚਰ) ਅਤੇ `std` ਤੋਂ ਬਿਨਾਂ ਵਰਤੋਯੋਗ ਸਾਂਝੀ ਉਡੀਕ-ਤਾਲਿਕਾ।
- `src/shm_ring.rs`: ਸਾਂਝੀ ਮੈਮੋਰੀ SPSC ਅਤੇ MPSC ਰਿੰਗਾਂ (`shm` ਫੀਚਰ)।
- `src/shm_slab.rs`: ਸਾਂਝੀ ਮੈਮੋਰੀ ਪੇਜਡ slab (`shm` ਫੀਚਰ)।
- `src/spin_stat.rs`: ਥ੍ਰੈੱਡ-ਲੋਕਲ ਪਰਹੇਜ਼ ਅਤੇ inflight ਪੜ੍ਹ-ਗਿਣਤੀਆਂ (`spin-stats` ਫੀਚਰ)।
- `src/error.rs`: `ShmError` (`shm` ਫੀਚਰ)।

## ਵਰਤੋਂ ਅਤੇ ਇੰਟਰਫੇਸ

ਪ੍ਰੋਸੈਸ ਦੇ ਅੰਦਰ ਰਿੰਗ, ਸਿੰਗਲ-ਸਲਾਟ ਅਤੇ ਖੰਡਿਤ ਕੈਂਡ ਸਭ `hio_queue::RawQueue` ਲਾਗੂ ਕਰਦੇ ਹਨ। push ਅਤੇ pop ਐਂਡਪੁਆਇੰਟ ਮੈਥਡ `unsafe` ਹਨ: ਕਾਲਰ ਨੂੰ ਯਕੀਨੀ ਬਣਾਉਣਾ ਪਵੇਗਾ ਕਿ ਹਰ ਕੈਂਡ ਵਿੱਚ ਸਿਰਫ਼ ਪਰਮਿਤ ਪ੍ਰੋਡਿਊਸਰ ਅਤੇ ਕਨਜ਼ਿਊਮਰ ਦੀ ਗਿਣਤੀ ਹੋਵੇ — SPSC ਵਿੱਚ ਇੱਕ ਪ੍ਰੋਡਿਊਸਰ ਇੱਕ ਕਨਜ਼ਿਊਮਰ, MPSC ਵਿੱਚ ਬਹੁ-ਪ੍ਰੋਡਿਊਸਰ ਇੱਕ ਕਨਜ਼ਿਊਮਰ, MPMC ਵਿੱਚ ਕੋਈ ਵੀ। `len`, `cap`, `is_empty` ਅਤੇ `is_full` ਸਿਰਫ਼-ਪੜ੍ਹਾਈ ਕਰਸਰ ਹਨ, ਸੁਰੱਖਿਅਤ ਤੌਰ 'ਤੇ ਸਾਂਝੇ ਕੀਤੇ ਜਾ ਸਕਦੇ ਹਨ। `MultiProducer` ਅਤੇ `MultiConsumer` ਉਹ ਕੈਂਡ ਚਿੰਨ੍ਹਿਤ ਕਰਦੇ ਹਨ ਜੋ ਕਈ ਪ੍ਰੋਡਿਊਸਰ ਜਾਂ ਕਨਜ਼ਿਊਮਰ ਦੀ ਆਗਾਹੀ ਦਿੰਦੇ ਹਨ; ਉੱਚ-ਪੱਧਰੀ ਚੈਨਲ ਇਸ ਦਾ ਉਪਯੋਗ ਐਂਡਪੁਆਇੰਟ ਹਾਂਡਲ ਦੇ ਕਲੋਨਿੰਗ ਨੂੰ ਸੀਮਿਤ ਕਰਨ ਲਈ ਕਰਦੇ ਹਨ। `LazySpscRing` ਸਿਰਫ਼ `RawQueue` ਲਾਗੂ ਕਰਦਾ ਹੈ; ਬਾਕੀ ਸੀਮਿਤ ਰਿੰਗ, ਸਿੰਗਲ-ਸਲਾਟ ਕੈਂਡ ਅਤੇ ਖੰਡਿਤ ਕੈਂਡ `RawSelectQueue` ਵੀ ਸਮਾਂਹਿਤ ਲਾਗੂ ਕਰਦੇ ਹਨ, ਸਲੈਕਟਰ ਦੀ ਦੋ-ਪੜਾਵੇਂ ਡਾਟਾ ਪ੍ਰਾਪਤੀ ਲਈ।

### ਸੀਮਿਤ ਰਿੰਗ

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
// SAFETY: ਇਹ ਉਦਾਹਰਨ ਇੱਕੋ-ਇੱਕ ਪ੍ਰੋਡਿਊਸਰ ਅਤੇ ਕਨਜ਼ਿਊਮਰ ਹੈ।
unsafe { ring.try_push(1_u32) }.unwrap();
assert_eq!(unsafe { ring.try_pop() }, Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(unsafe { ring.push_batch(&mut src) }, 2);
```

ਪੂਰਾ ਚਲਣਯੋਗ ਵਰਜਨ `examples/queue_basic.rs` ਵਿੱਚ ਹੈ (ਸਿੰਗਲ-ਸਲਾਟ ਹਥਾਓੜੀ ਅਤੇ ਖੰਡਿਤ ਕੈਂਡ ਦਾ ਵੀ ਪ੍ਰਦਰਸ਼ਨ)।

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` ਤਰਕਸ਼ੀਲ ਆਮਦਨੀ `cap` ਵਾਲਾ ਕੈਂਡ ਬਣਾਉਂਦੇ ਹਨ।

`SpscRing` ਅਤੇ `LazySpscRing` `unsafe push_batch` ਅਤੇ `unsafe pop_batch` ਪ੍ਰਦਾਨ ਕਰਦੇ ਹਨ, `MpscRing` `unsafe pop_batch` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ (ਕਾਲਰ ਇੱਕੋ-ਇੱਕ ਕਨਜ਼ਿਊਮਰ ਹੋਣਾ ਚਾਹੀਦਾ ਹੈ)। SPSC ਦਾ `unsafe pop_batch_mapped` ਜਦੋਂ ਮੈਪ ਕਲੋਜ਼ panic ਕਰਦਾ ਹੈ ਤਦ ਵੀ ਕਨਜ਼ਿਊਮਰ ਕਰਸਰ ਅੱਗੇ ਵਧਾਉਂਦਾ ਹੈ, ਕੱਢੀ ਪਹਿਲਾਂ ਸਲਾਟ ਦੁਬਾਰਾ ਪੜ੍ਹੀ ਨਹੀਂ ਜਾਂਦੀ; ਮੈਪ ਕਲੋਜ਼ ਉਹੀ ਰਿੰਗ ਦੇ ਔਰ-ਕਾਲ ਜੋੜ੍ਹ ਨਹੀਂ ਕਰ ਸਕਦਾ। `LazySpscRing` ਪਹਿਲੀ ਲਿਖਾਈ ਤੋਂ ਪਹਿਲਾਂ ਸਲਾਟ ਗਿਣੀ ਨਹੀਂ ਵੰਡਦਾ, `is_allocated` ਉਸ ਅਵਸਥਾ ਦੀ ਰਿਪੋਰਟ ਕਰਦਾ ਹੈ।

`MpscRing` ਅਤੇ `MpmcRing` ਅੰਦਰੂਨੀ ਟਿੱਕਟ ਨੰਬਰ ਰਿੰਗ `TurnRing` ਸਾਂਝਾ ਕਰਦੇ ਹਨ, ਟਿੱਕਟ ਨੰਬਰ ਅਨੁਸਾਰ ਸਲਾਟ ਦੀ ਪਛਾਣ ਕਰਦੇ ਹਨ, `Release` ਸਲਾਟ ਸੀਲ ਨਾਲ ਤੱਟ ਪ੍ਰਕਾਸ਼ਿਤ ਕਰਦੇ ਹਨ ਅਤੇ ਅਸਮਾਨ ਬੇਰਿਅਰ (ਪ੍ਰੋਡਿਊਸਰ ਫਾਰਮ ਬੇਰਿਅਰ, ਰੁਕੇ ਪੱਖ ਦਾ ਭਾਰੀ ਬੇਰਿਅਰ) ਲਗਾਉਂਦੇ ਹਨ, ਸਲੈਕਟਰ ਦੀ ਖਾਲੀ ਕੈਂਡ ਝਲਕ ਨਾਲ ਜੋੜ੍ਹੇ ਵਿੱਚ; `MpscRing` ਦਾ ਕਨਜ਼ਿਊਮਰ ਪੱਖ ਸਿਰਫ਼ ਆਪਣਾ ਕੈਸ਼ ਸ਼ਬਦ ਲਿਖਦਾ ਹੈ, CAS ਨਹੀਂ ਕਰਦਾ।

### ਸਿੰਗਲ-ਸਲਾਟ ਹਥਾਓੜੀ ਅਤੇ ਖੰਡਿਤ ਕੈਂਡ

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
// SAFETY: ਇਹ ਉਦਾਹਰਨ ਇੱਕੋ-ਇੱਕ ਪ੍ਰੋਡਿਊਸਰ ਅਤੇ ਕਨਜ਼ਿਊਮਰ ਹੈ।
unsafe { seg.push(2_u32) };
assert_eq!(unsafe { seg.try_pop() }, Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` ਆਮਦਨੀ ਨਹੀਂ ਲੈਂਦੇ, ਤਰਕਸ਼ੀਲ ਆਮਦਨੀ 1 ਠਿਕ ਹੈ, ਅਵਸਥਾ ਅਤੇ ਸਲਾਟ ਢਾਂਚੇ ਦੇ ਅੰਦਰ ਓਨਲਾਈਨ ਹਨ।

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` ਅਸੀਮਿਤ ਕੈਂਡ ਬਣਾਉਂਦੇ ਹਨ। `push` ਅਸਫਲਤਾ ਨਹੀਂ ਪ੍ਰਤੀਸ਼ੰਸਤ ਕਰਦਾ, ਪਰ `unsafe` ਹੈ, ਕਾਲਰ ਇੱਕੋ-ਇੱਕ ਪ੍ਰੋਡਿਊਸਰ ਹੋਣਾ ਚਾਹੀਦਾ ਹੈ; `try_pop` ਵੀ ਇੱਕੋ-ਇੱਕ ਕਨਜ਼ਿਊਮਰ ਦੀ ਮੰਗ ਕਰਦਾ ਹੈ। `trim_spare` ਸਬ-ਪੂਲ ਵਿੱਚ ਬਲਾਕ ਛੁਡਾਉਂਦਾ ਹੈ ਅਤੇ ਗਿਣਤੀ ਪ੍ਰਤੀਸ਼ੰਸਤ ਕਰਦਾ ਹੈ।

### ਜਾਗਜਾਗੀ, ਵਿਹਲਾਸ਼ੀ ਅਤੇ ਥਾਕ

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// ਪਾਸ਼ੀ: ਟਾੱਟਰ ਜਾਗਿਆ ਹੋਵੇ ਤਾਂ true ਪ੍ਰਤੀਸ਼ੰਸਤ ਹੁੰਦਾ ਹੈ, ਪ੍ਰਣਾਲੀ ਕਾਲ ਦੀ ਲੋੜ ਨਹੀਂ; ਰਾਹ ਵਿੱਚ ਜਾਗਜਾਗੀ ਨਿਸ਼ਚਿਤ ਹੋਵੇ ਨਾ ਤਾਂ ਆਪਣੇ-ਆਪ ਪ੍ਰਣਾਲੀ ਕਾਲ ਚਲਾਉਂਦਾ ਹੈ
let already_awake = flag.mark_notified();
// ਟਾੱਟਰ ਲੂਪ: IDLE ਪ੍ਰਕਾਸ਼ਿਤ ਕਰਦਾ ਹੈ, ਪ੍ਰਤੀਸ਼ੰਸਤ ਕਰਦਾ ਹੈ ਕਿ ਕੀ ਕਿਸੇ ਸੰਕਲਪਕ ਜਾਗਜਾਗੀ ਦੀ ਮੌਜੂਦਗੀ ਹੈ
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

ਪੂਰਾ ਚਲਣਯੋਗ ਵਰਜਨ `examples/wake_backoff.rs` ਵਿੱਚ ਹੈ।

`AwakeFlag` ਦਾ `new` `AWAKE` ਅਵਸਥਾ ਪ੍ਰਤੀਸ਼ੰਸਤ ਕਰਦਾ ਹੈ; `set_awake` ਉਡੀਕਦਾ ਸੂਚਨਾ ਮਿਟਾਉਂਦਾ ਹੈ, `reset_to_idle` ਥਾਕ ਤੋਂ ਪਹਿਲਾਂ `IDLE` ਪ੍ਰਕਾਸ਼ਿਤ ਕਰਦਾ ਹੈ। `mark_notified` ਜਾਗਜਾਗੀ ਦਾ ਰਿਕਾਰਡ ਰੱਖਦਾ ਹੈ ਅਤੇ ਰਿਪੋਰਟ ਕਰਦਾ ਹੈ ਕਿ ਕੀ ਇਸ ਵਾਰ ਪ੍ਰਣਾਲੀ ਕਾਲ ਦੀ ਲੋੜ ਹੈ: ਟਾੱਟਰ ਜਾਗੀਲ ਹੋਵੇ ਤਾਂ ਸੱਚ ਪ੍ਰਤੀਸ਼ੰਸਤ; ਸਿਰਫ਼ `NOTIFIED` ਬਿੱਟ ਹੋਵੇ ਤਾਂ ਦੂਜੇ ਪਾਸ਼ੀ ਦੀ ਕਾਲ ਅਜੇ ਰਾਹ ਵਿੱਚ ਹੈ, ਪਹਿਲਾਂ ਸੀਮਿਤ ਝਮੀ-ਮੀ ਛੱਡ ਕੇ ਉਸਦੀ ਨਿਸ਼ਚਿਤਤਾ ਦੀ ਉਡੀਕ, ਜੇ ਟਾੱਟਰ `AWAKE` ਵਿੱਚ ਬਦਲ ਜਾਵੇ ਤਾਂ ਪਹੁੰਚੀ ਮੰਨੀ ਜਾਂਦੀ ਹੈ, ਜੇ ਦਾਅਵਾ ਮੁੱਕਵਾਇਆ ਜਾਵੇ ਤਾਂ ਦੁਬਾਰਾ ਦਾਅਵਾ ਕਰਕੇ ਜhਾਲਾ ਪ੍ਰਤੀਸ਼ੰਸਤ, ਕਾਲਰ ਪ੍ਰਣਾਲੀ ਕਾਲ ਚਲਾਉਂਦਾ ਹੈ।

`BackoffCfg::new(spin_limit, yield_limit)` ਬਜਟ ਨਿਰਧਾਰਿਤ ਕਰਦਾ ਹੈ; `Backoff::new` ਵਰਤਮਾਨ ਸਭਾਅਵੇਂ ਢਾਂਚੇ ਦਾ ਆਨੁਮਾਨਿਕ ਕਰਦਾ ਹੈ, `with_cfg` ਸਪਸ਼ਟ ਢਾਂਚੇ ਦਾ ਆਨੁਮਾਨਿਕ ਕਰਦਾ ਹੈ, `with_profile` `HardwareProfile` ਤੋਂ ਊਰਜਾਤ ਝਮੀ-ਮੀ ਅਤੇ ਛੱਡੀ ਡੂੰਘਾਈ ਲੈਂਦਾ ਹੈ, `for_selector_wait` ਸਲੈਕਟਰ ਬਲਾਕਿੰਗ ਉਡੀਕ ਲਈ ਵਰਤਦਾ ਹੈ। `spin`, `snooze`, `yield_now` ਲੜੀ ਅੱਗੇ ਵਧਾਉਂਦੇ ਹਨ, `is_done` ਬਜਟ ਖ਼ਤਮ ਹੋਣ ਦੀ ਰਿਪੋਰਟ ਕਰਦਾ ਹੈ, `reset` ਨਵੇਂ ਸਿਰੇ ਤੋਂ ਸ਼ੁਰੂ ਕਰਦਾ ਹੈ। `set_cfg` ਪ੍ਰੋਸੈਸ-ਪੱਧਰੀ ਢਾਂਚੇ 'ਤੇ ਲਾਗੂ ਕਰਦਾ ਹੈ, `active_cfg` ਪ੍ਰਭਾਵਸ਼ਾਲੀ ਢਾਂਚਾ ਪ੍ਰਤੀਸ਼ੰਸਤ ਕਰਦਾ ਹੈ।

`hio_queue::park` ਮਾਡਿਊਲ ਦੇ `wait`, `wait_timeout`, `wake_one`, `wake_all` `AtomicU32` 'ਤੇ ਕੰਮ ਕਰਦੇ ਹਨ। `Doorbell` `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` ਅਤੇ `park_until` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

### ਮੂਲ ਕੈਂਡ ਇੰਟਰਫੇਸ

`RawQueue` `Item` ਅਤੇ `IS_BOUNDED` ਪਰਿਭਾਸ਼ਿਤ ਕਰਦਾ ਹੈ, ਅਤੇ ਹੇਠ ਲਿਖੇ ਮੈਥਡ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ:

- `unsafe try_push_ptr`: ਇੰਡਰਿੰਗ ਤੋਂ ਇੱਕ ਤੱਟ ਘੁਮਾਉਂਦਾ ਹੈ, ਸਫਲਤਾ 'ਤੇ ਮਾਲਕੀ ਕੈਂਡ ਕੋਲ ਸੌਂਪੀ ਜਾਂਦੀ ਹੈ।
- `unsafe try_push`, `unsafe try_push_one`: ਮੁੱਲ ਅਨੁਸਾਰ ਭਰਨਾ, ਅਸਫਲਤਾ 'ਤੇ ਮੂਲ ਮੁੱਲ ਪ੍ਰਤੀਸ਼ੰਸਤ; ਕਾਲਰ ਉਸ ਕੈਂਡ ਦਾ ਪਰਮਿਤ ਪ੍ਰੋਡਿਊਸਰ ਹੋਣਾ ਚਾਹੀਦਾ ਹੈ। `try_push_one` ਸਿਰਫ਼ ਇੱਕ ਵਾਰ ਝਲਕਦਾ ਹੈ: ਭਰਿਆ ਰਿੰਗ ਤੁਰੰਤ ਅਸਫਲ, ਬਲਾਕਿੰਗ ਪਾਸ਼ੀ ਵਾਲੇ ਭਰਿਆ-ਰਿੰਗ ਕ੍ਰਾਸਿੰਗ ਝਮੀ-ਮੀ ਨਹੀਂ ਚਲਾਇੰਦਾ, ਇਸ ਕਰਕੇ ਅਸਮਾਂਹਿਤ ਪਾਸ਼ੀ ਅਤੇ `try_send` ਆਪਣੇ ਆਪ ਰੀ-ਟ੍ਰਾਈ ਬਜਟ ਹੱਥ ਵਿੱਚ ਰੱਖਦੇ ਹਨ।
- `unsafe try_pop`, `unsafe try_pop_final`: ਤੱਟ ਕੱਢਦਾ ਹੈ; ਕਾਲਰ ਉਸ ਕੈਂਡ ਦਾ ਪਰਮਿਤ ਕਨਜ਼ਿਊਮਰ ਹੋਣਾ ਚਾਹੀਦਾ ਹੈ, ਬਾਅਦ ਵਾਲਾ ਉਡੀਕ ਅਤੇ ਚੁਣਾਵੀਂ ਰਸਤੀ ਲਈ ਦੁਬਾਰਾ ਪੜ੍ਹਾਈ ਲਈ ਹੈ।
- `len`, `cap`, `is_empty`, `is_full`: ਲੰਬਾਈ ਅਤੇ ਆਮਦਨੀ ਦੀ ਪੜਤਾਲ, ਅਸੀਮਿਤ ਕੈਂਡ ਦਾ `cap` `None` ਪ੍ਰਤੀਸ਼ੰਸਤ ਕਰਦਾ ਹੈ।

`RawSelectQueue` `Token` ਅਤੇ `CLAIM_ON_SELECT` ਜੋੜਦਾ ਹੈ, ਅਤੇ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ:

- `unsafe try_select`: ਅਗਲਾ ਪੜ੍ਹਨਯੋਗ ਤੱਟ ਚੁਣਨ ਦੀ ਕੋਸ਼ਿਸ਼ ਕਰਕੇ ਟਾਕਨ ਪ੍ਰਤੀਸ਼ੰਸਤ; `CLAIM_ON_SELECT` ਸੱਚ ਹੋਵੇ ਤਾਂ ਸਮਾਂਹਿਤ ਸਲਾਟ ਖਾਲੀ ਕਰ ਲੈਂਦਾ ਹੈ।
- `unsafe read_token`: ਟਾਕਨ ਅਨੁਸਾਰ ਤੱਟ ਬਾਹਰ ਕੱਢਦਾ ਹੈ।
- `unsafe drop_token`：ਪੜ੍ਹੇ ਨਾ ਗਏ slot-ਵਾਲੇ token ਨੂੰ ਛੱਡ ਦਿੰਦਾ ਹੈ; `CLAIM_ON_SELECT` true ਹੋਣ ’ਤੇ ਕਾਲ ਕਰਨਾ ਲਾਜ਼ਮੀ ਹੈ।

`MpmcRing`、`OneMpmc`、`MpmcSeg` ਅਤੇ `MpmcShardSeg` ਦਾ `CLAIM_ON_SELECT` true ਹੈ, ਬਾਕੀ implementationਾਂ ਲਈ false ਹੈ।

`CachePad<T>` ਮੁੱਲ ਨੂੰ cache line ਅਨੁਸਾਰ align ਕਰਦਾ ਹੈ, `CachePad::new` ਨਾਲ construct ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਅਤੇ public fields ਸਿੱਧੇ ਅੰਦਰਲਾ ਮੁੱਲ ਰੱਖਦੇ ਹਨ।

### ਪ੍ਰਕਿਰਿਆਵਾਂ-ਦਰਮਿਆਨ ਉਡੀਕ

`OsSharedPark` `hio_trait::SharedPark` ਦੇ `wait_u32`、`wake_one` ਅਤੇ `wake_all` ਨੂੰ implement ਕਰਦਾ ਹੈ। macOS `dlsym` ਰਾਹੀਂ `os_sync_wait_on_address` ਨੂੰ resolve ਕਰਦਾ ਹੈ, Linux `FUTEX_WAIT_BITSET` ਅਤੇ monotonic clock deadline ਵਰਤਦਾ ਹੈ, Miri intra-process table ਵਰਤਦਾ ਹੈ; ਹੋਰ systems `Unsupported` ਵਾਪਸ ਕਰਦੇ ਹਨ। Intra-process table address hash ਦੇ ਅਨੁਸਾਰ buckets ਵਿੱਚ ਵੰਡੀ ਜਾਂਦੀ ਹੈ, `wake_one` ਪੂਰੇ bucket ਨੂੰ ਜਗਾਉਂਦਾ ਹੈ, bucket ਦੇ ਹੋਰ waiters ਆਪਣੇ-ਆਪਣੇ ਮੁੱਲ ਦੁਬਾਰਾ ਜਾਂਚ ਕੇ ਮੁੜ park ਕਰ ਲੈਂਦੇ ਹਨ; ਟਕਰਾਉਂਦੇ addresses ਕਾਰਨ ਕੋਈ ਵੀ wake-up ਗੁਆਚਦਾ ਨਹੀਂ।

`ShmParkTable<BUCKET>` shared region ਦੇ header ’ਤੇ ਸਥਿਤ waiting count table ਹੈ, ਜਿਸ ਵਿੱਚ `magic`、`region_hash` ਅਤੇ `wait_cnt_li` ਹਨ; `init_in_place(region_hash)` ਨਾਲ initialization ਹੁੰਦੀ ਹੈ। ਹਰ bucket ਦੇ word ਵਿੱਚ rotation epoch ਉੱਪਰਲੇ 16 bits ਵਿੱਚ ਅਤੇ ਮੌਜੂਦਾ epoch ਦਾ wait count ਹੇਠਲੇ 16 bits ਵਿੱਚ ਰੱਖਿਆ ਜਾਂਦਾ ਹੈ। Windows ’ਤੇ cross-process waiting `epoch & 15` ਦੇ ਅਨੁਸਾਰ 16 named semaphores ਨੂੰ rotate ਕਰਦੀ ਹੈ, ਇੱਕੋ bucket ਦੇ ਵੱਖਰੇ addresses ਆਪਸ ਵਿੱਚ wake-up steal ਨਹੀਂ ਕਰਦੇ।

`ShmParkCtx::new(table, base_addr)` waiting table ਨੂੰ ਮੌਜੂਦਾ process ਦੇ mapping base address ਨਾਲ bind ਕਰਦਾ ਹੈ; `rel_offset` atomic address ਨੂੰ mapping-ਅੰਦਰਲੇ offset ਵਿੱਚ ਬਦਲਦਾ ਹੈ। Windows ’ਤੇ ਇਹ context cross-process waiting ਲਈ ਖੋਲ੍ਹੇ named semaphore handles ਰੱਖਦਾ ਹੈ, context ਦੇ drop ਹੋਣ ’ਤੇ ਸਾਰੇ ਨੂੰ ਇਕੱਠੇ `CloseHandle` ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਹੁਣ process-level permanent cache ਨਹੀਂ ਰਹਿੰਦਾ।

### shared-memory ring ਅਤੇ paging structures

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

ਪੂਰੀ ਤਰ੍ਹਾਂ ਚੱਲਣਯੋਗ version `examples/shm_ring.rs` ਵਿੱਚ ਹੈ।

`ShmSpscRing` ਅਤੇ `ShmMpscRing` ਦਾ shared region base address ਘੱਟੋ-ਘੱਟ 128 bytes align ਹੋਣਾ ਚਾਹੀਦਾ ਹੈ; `ShmRingHdr`、`ShmProducerLine`、`ShmConsumerLine` ਕ੍ਰਮਵਾਰ offset 0、128、256 ’ਤੇ ਸਥਿਤ ਹਨ। ਦੋਵਾਂ ringਾਂ ਦੇ element type ਲਈ `Copy` ਲਾਜ਼ਮੀ ਹੈ; `ShmPagedSlab` ਲਈ `ShmPlain` ਲਾਜ਼ਮੀ ਹੈ—ਅਰਥਾਤ ਬਿਨਾਂ padding, ਬਿਨਾਂ pointers ਅਤੇ ਕਿਸੇ ਵੀ bit pattern ਨਾਲ valid `Copy` type। Scalars ਅਤੇ arrays ਲਈ implement ਹੋ ਚੁੱਕੀ ਹੈ। `usize` ਅਤੇ `isize` ਦੋਵਾਂ ਪਾਸਿਆਂ ਦੇ ਸਮਾਨ word width ਨਾਲ ਵਰਤੇ ਜਾਂਦੇ ਹਨ; cross-architecture sharing ’ਤੇ fixed-width types ਵਰਤਣੇ ਪੈਣਗੇ।

`#[repr(C)]` ਨਾਲ custom structs ਜਦੋਂ fields ਵਿੱਚ padding ਨਾ ਹੋਵੇ ਤਾਂ ਖੁਦ implement ਕੀਤੇ ਜਾ ਸਕਦੇ ਹਨ:

```rust
use hio_queue::ShmPlain;

#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
  seq: u64,
  value: u32,
  tag: u32,
}

// SAFETY: Fields ਬਿਨਾਂ padding ਦੇ ਨੇੜਿਓਂ arranged ਹਨ, integers ਦੇ ਸਾਰੇ bit patterns valid ਹਨ।
unsafe impl ShmPlain for Row {}
```

Construction ਅਤੇ attachment:

- `required_byte_len(cap)` ਸਟੀਕ byte count ਵਾਪਸ ਕਰਦਾ ਹੈ।
- `init_in_slice` writable slice ਅੰਦਰ initialize ਕਰਦਾ ਹੈ।
- `unsafe init_raw` raw mapping pointer ’ਤੇ initialize ਕਰਦਾ ਹੈ।
- `unsafe attach_raw` ਅਤੇ `unsafe attach_shm` already-initialized mapping ’ਤੇ attach ਕਰਦੇ ਹਨ; `attach_shm` `hio_trait::ShmRegion` ਲੈਂਦਾ ਹੈ।

`ShmSpscRing` ਵਿੱਚ `try_push`、`push_batch`、`try_pop`、`pop_batch`、`len`、`is_empty`、`is_full`、`cap` ਪ੍ਰਦਾਨ ਕੀਤੇ ਜਾਂਦੇ ਹਨ। `ShmMpscRing` ਵਿੱਚ `try_push`、`try_pop`、`len`、`is_empty`、`cap` ਪ੍ਰਦਾਨ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।

SPSC ring producer ਅਤੇ consumer states ਨੂੰ ਵੱਖ ਕਰਦਾ ਹੈ, ਇਸ ਲਈ ਹਰ working process PID ਲਈ ਇੱਕ ring ਵਰਤਣਾ ਉਚਿਤ ਹੈ। MPSC ring ਮੰਨਦਾ ਹੈ ਕਿ producers ਆਪਸ ਵਿੱਚ ਭਰੋਸੇਯੋਗ ਹਨ: ਜੇ producer `tail` claim ਕਰਨ ਤੋਂ ਬਾਅਦ ਅਤੇ `slot.turn` publish ਕਰਨ ਤੋਂ ਪਹਿਲਾਂ crash ਹੋ ਜਾਵੇ, consumer ਉਸ ਅਪੂਰਣ slot ’ਤੇ ਰੁਕ ਜਾਵੇਗਾ।

`ShmPagedSlab<T: ShmPlain>` fixed pre-mapped region ਅੰਦਰ slots allocate ਕਰਦਾ ਹੈ ਅਤੇ `required_byte_len(page_cnt, slot_per_page)`、`init_in_slice`、`unsafe init_raw`、`unsafe attach_raw`、`capacity`、`alloc`、`update`、`free`、`try_read_snapshot` ਅਤੇ `for_each_live` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

ਜੇ `update` ਦਾ closure panic ਕਰੇ, slot update ਤੋਂ ਪਹਿਲਾਂ ਦੀ `TAG_LIVE` state ਵਿੱਚ ਵਾਪਸ ਆ ਜਾਂਦਾ ਹੈ; payload ਨਹੀਂ ਲਿਖਿਆ ਜਾਂਦਾ ਅਤੇ ਪੁਰਾਣਾ handle ਵੈਧ ਰਹਿੰਦਾ ਹੈ। Allocated slots ਉਨ੍ਹਾਂ bitmap bits ਨੂੰ ਵੀ ਠੀਕ ਕਰਦੇ ਹਨ ਜੋ late `free` ਦੁਆਰਾ ਗਲਤੀ ਨਾਲ clear ਕੀਤੇ ਗਏ ਹੋਣ।

ਜੇ writer `alloc` ਜਾਂ `update` ਦੇ ਵਿਚਕਾਰ crash ਹੋ ਜਾਵੇ, ਉਹ slot ਸਥਾਈ ਤੌਰ ’ਤੇ writing state ਵਿੱਚ ਰਹਿੰਦਾ ਹੈ: `free`、`update` ਅਤੇ `try_read_snapshot` ਉਸ ਲਈ ਹਮੇਸ਼ਾ fail ਹੋਣਗੇ, ਅਤੇ ਉਹ slot ਮੁੜ allocate ਨਹੀਂ ਹੋਵੇਗਾ। Ring ਪਾਸੇ ਦੀ crash boundary `src/shm_ring.rs` ਦੀ module documentation ਵਿੱਚ ਦਰਜ ਹੈ; slab ਪਾਸੇ ਦੀ boundary ਇਹੀ ਧਾਰਾ ਹੈ।

Slot states ਨੂੰ `TAG_FREE`、`TAG_WRITING`、`TAG_LIVE`、`TAG_RETIRED` ਨਾਲ mark ਕੀਤਾ ਜਾਂਦਾ ਹੈ; generation `SHM_GEN_MAX` ਤੱਕ ਪਹੁੰਚਣ ਮਗਰੋਂ slot ਸਥਾਈ ਤੌਰ ’ਤੇ retired ਹੋ ਜਾਂਦਾ ਹੈ। `ShmHandle` page number, slot number ਅਤੇ generation ਨੂੰ pack ਕਰਦਾ ਹੈ ਅਤੇ `new`、`page_idx`、`slot_idx`、`r#gen`、`to_u64` ਅਤੇ `from_u64` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

`ShmError` ਵਿੱਚ `BadMagic`、`VersionMismatch`、`KindMismatch`、`LayoutMismatch`、`Unaligned`、`BufferTooSmall`、`InvalidCap` ਅਤੇ `SlabFull` ਸ਼ਾਮਲ ਹਨ। `ShmSlabHdr` exported slab header structure ਹੈ; slot structures externally export ਨਹੀਂ ਹਨ।

## performance evaluation ਵੇਰਵੇ

${ ./bench/detail.md }
