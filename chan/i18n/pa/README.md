# hio_chan

hio ਦੇ ਚੈਨਲ ਲਾਇਬਰੇਰੀ: ਇੱਕੋ ਨਾ-ਲਾਕਿੰਗ ਕੋਇੰਊ ਕੋਰ ਨੇ ਇੱਕੋ ਵੇਲੇ ਬਲਾਕਿੰਗ ਅਤੇ ਐਸਿੰਕ ਏਂਡਪੁਆਇੰਟ ਦੋਵੇਂ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

ਚੈਨਲ ਸਿਰਜਣ ਵੇਲੇ ਸਟੈਟਿਕ ਕਿਸਮ ਤੈਅ ਹੁੰਦੀ ਹੈ, ਏਂਡਪੁਆਇੰਟ ਜ਼ੀਰੋ-ਕੋਪੀ ਨਾਲ ਦਿਸ਼ਾ ਬਦਲ ਸਕਦੇ ਹਨ। ਸਸਪੈਂਡ ਅਤੇ ਵੇਕ ਦੀਆਂ ਵੇਟ ਨੋਡ ਆਵੇਣੂਤ ਜਾਂ ਕਾਲਰ ਸਟੈਕ ਫਰੇਮ ਉੱਤੇ ਨਿਸ਼ਚਿਤ ਹੁੰਦੀਆਂ ਹਨ, ਨਿਯਮਿਤ ਭੇਜਣ-ਮਿਲਣ ਵਿੱਚ ਹੀਪ ਮੈਮੋਰੀ ਦੀ ਵੰਡ ਨਹੀਂ ਹੁੰਦੀ।

## ਪ੍ਰਗਤੀ ਮੁਲਾਂਕਣ

${ ./bench.md }

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਸਟੈਕ-ਨਿਸ਼ਚਿਤ ਵੇਟ ਨੋਡ: `SingleWait` ਚੈਨਲ ਕੋਰ ਦੇ ਅੰਦਰ ਇਨਲਾਈਨ ਹੈ, `WaitNode` ਸਿੱਧਾ `RecvFut`, `SendFut` ਦਾ ਫੀਲਡ ਹੈ, ਐਸਿੰਕ ਸਸਪੈਂਡ ਅਤੇ ਬਲਾਕਿੰਗ ਸਸਪੈਂਡ ਇੱਕੋ ਸਟੇਟ ਮੈਸ਼ੀਨ ਸਾਂਝਾ ਕਰਦੇ ਹਨ, ਵੇਟ ਪਾਥ ਵਿੱਚ ਬਕਸਿੰਗ ਨਹੀਂ ਹੁੰਦੀ।
- ਸਟੈਟਿਕ ਕਿਸਮ: `spsc`, `mpsc`, `mpmc` ਕੰਪਾਈਲ-ਟਾਈਮ ਉੱਤੇ ਕੋਇੰਊ ਆਵਰਜਾਨੀ, ਪ੍ਰੋਡਿਊਸ ਅਤੇ ਕੰਜੂਮ ਕਾਰਡੀਨੈਲਿਟੀ, ਅਤੇ ਵੇਟ ਰੈਜਿਸਟਰੀ ਚੁਣਦੇ ਹਨ; `Single` ਅਤੇ `Multi` ਇਹ ਚਿੰਨ੍ਹ ਕਰਦੇ ਹਨ ਕਿ ਹੈਂਡਲ ਕਲੋਨ ਅਤੇ ਕ੍ਰਾਸ-ਥ੍ਰਿੱਡ ਸਾਂਝੇ ਕੀਤੇ ਜਾ ਸਕਦੇ ਹਨ।
- ਬਲਾਕਿੰਗ ਅਤੇ ਐਸਿੰਕ ਏਂਡਪੁਆਇੰਟਾਂ ਦਾ ਅੰਤਰਕਿਰਿਆ: ਚਾਰ ਕੰਸਟ੍ਰਕਸ਼ਨ ਕੰਬੀਨੇਸ਼ਨਾਂ ਬਲਾਕਿੰਗ ਭੇਜਣ-ਮਿਲਣ, ਐਸਿੰਕ ਭੇਜਣ-ਮਿਲਣ ਅਤੇ ਮਿਸ਼ਰਤ ਭੇਜਣ-ਮਿਲਣ ਨੂੰ ਕਵਰ ਕਰਦੀਆਂ ਹਨ; `into_async`, `into_blocking` ਕੋਰ ਮੁੱਲਕਾਰਤਾ ਸਿੱਧਾ ਸੰਕ੍ਰਿਤ ਕਰਦੇ ਹਨ, ਡੇਟਾ ਨਹੀਂ ਕਾਪੀ ਹੁੰਦਾ।
- ਇਕ ਵਾਰੀ ਐਟਮਿਕ ਰਿੱਡ-ਰਾਈਟ ਇਕਸ਼ਾਟ ਚੈਨਲ: `oneshot` ਭੇਜਣ-ਵਾਲੇ ਅਤੇ ਮਿਲਣ-ਵਾਲੇ ਦੀਆਂ ਆਪਣੀਆਂ ਆਉਟ-ਫਲੈਗਾਂ ਨਾਲ ਕੋਰ ਦੇ ਮਾਲਕੀ ਦਿਰਦਾ ਹੈ, ਪੂਰੀ ਹੋਈ ਰਾਊਂਡ ਵਿੱਚ ਮਿਲਣ-ਵਾਲੇ ਪਾਸੇ ਕੋਈ ਐਟਮਿਕ ਆਪਰੇਸ਼ਨ ਨਹੀਂ; `OneshotPool` ਕੋਰ ਦੁਬਾਰਾ ਵਰਤਦਾ ਹੈ ਤਾਂ ਕਿ ਦੁਹਰਾਈ ਵੰਡ ਤੋਂ ਬਚਿਆ ਜਾ ਸਕੇ।
- ਕਲੋਜ਼ ਬ੍ਰਾਡਕਾਸਟ: `NullQueue` ਸੁਨੇਹੇ ਨਹੀਂ ਲੈਂਦੀ, ਸਿਰਫ਼ ਸਾਰੇ ਭੇਜਣ-ਵਾਲੇ ਬੰਦ ਹੋ ਚੁੱਕੇ ਹਨ ਇਹ ਬ੍ਰਾਡਕਾਸਟ ਕਰਦੀ ਹੈ; `CloseHandle` ਕਲੋਨ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ, ਅਖਰੀ ਹੈਂਡਲ ਮੁਕਤ ਹੋਣ ਜਾਂ ਸਪਸ਼ਟ `close` ਉੱਤੇ ਮਿਲਣ-ਵਾਲੇ ਨੂੰ ਵੇਕ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- ਸੰਕੁਚਿਤ ਵੇਟ ਗਰੁੱਪ: `WaitGroup` ਵੇਟ ਬਿੱਟ, ਗਾਰਡ ਗਿਣਤੀ ਅਤੇ ਮਾਲਕ ਗਿਣਤੀ ਨੂੰ ਇੱਕੋ 64-ਬਿੱਟ ਐਟਮਿਕ ਵਰਡ ਵਿੱਚ ਪੈਕ ਕਰਦਾ ਹੈ, `guard` ਅਤੇ ਗਾਰਡ ਦਿਸਪੋਜ਼ਲ ਪ੍ਰਤੀ ਇੱਕ ਐਟਮਿਕ ਅੱਪਡੇਟ ਕਰਦੇ ਹਨ; `InlineWaitGroup` ਸਿੱਧਾ ਇਨਬੈਡ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ।
- ਰਾਊਟਿੰਗ ਪ੍ਰਮਿਟਿਵ: `Select` ਬਿੱਟਮੈਪ ਰਾਹੀਂ ਵੱਧ ਤੋਂ ਵੱਧ 64 ਚੈਨਲਾਂ ਦੇ ਪਹੁੰਚ ਸੰਘਟਨ ਦਰਜ਼ ਕਰਦਾ ਹੈ, ਸੀਮਾ ਪਾਰ ਹੋਣ 'ਤੇ ਜ਼ਰੂਰਤ ਮੁਤਾਬਕ ਓਵਰਫਲੋ ਵਰਡ ਜੋੜਦਾ ਹੈ, ਬਲਾਕਿੰਗ ਅਤੇ ਐਸੰਕ ਪਾਈਡ ਦਾ ਸਮਰਥਨ ਕਰਦਾ ਹੈ; ਸਕ੍ਰਿਯਾ ਸਲਾਟ ਸਮ-ਪ੍ਰਕਾਰ ਹੋਣ 'ਤੇ ਪੂਰੇ ਚੱਕਰ ਦਾ ਸਕੈਨ ਮੋਨੋਮੋਰਫਿਕ ਫੰਕਸ਼ਨ ਦੇ ਅੰਦਰ ਸਮਪੂਰਨ ਹੁੰਦਾ ਹੈ। `TypedSelect` ਸਿਗਨੇਚਰ ਵਿੱਚ ਰਿਸੀਵਰ ਟਾਈਪ ਨਿਰਧਾਰਤ ਕਰਦਾ ਹੈ, ਰਨਟਾਈਮ 'ਤੇ `Select` ਦੀ ਉਹੀ ਰਾਊਂਡ-ਰੋਬਿਨ ਰਾਊਟਿੰਗ 'ਤੇ ਚਲਦਾ ਹੈ, ਸਿਰਫ਼ ਟਾਈਪ ਪੈਰਾਮੀਟਰ ਕੰਪਾਈਲ-ਟਾਈਮ 'ਤੇ ਵਿਭਿੰਨ-ਪ੍ਰਕਾਰ ਰਿਸੀਵਰਾਂ ਨੂੰ ਅਸਵੀਕਾਰ ਕਰਦਾ ਹੈ; `Multiplex` ਹਰ-ਚੈਨਲ ਭਾਰ ਦੇ ਅਨੁਸਾਰ ਆਈਸੋਮਾਰਫਿਕ ਚੈਨਲਾਂ ਨੂੰ ਖਾਲੀ ਕਰਦਾ ਹੈ।
- ਇੱਕੋ-ਥ੍ਰਿੱਡ ਚੈਨਲ: `*_local_async` `!Send` ਏਂਡਪੁਆਇੰਟ ਪ੍ਰਤਿਦਾਨ ਕਰਦੇ ਹਨ, ਕੰਪਾਈਲਰ ਯਕੀਨੀ ਬਣਾਉਂਦਾ ਹੈ ਕਿ ਦੋਵੇਂ ਸਿਰੇ ਇੱਕੋ ਥ੍ਰਿੱਡ ਵਿੱਚ ਰਹਿਣ, ਕੋਰ ਇਸ ਕਰਕੇ ਸਾਰੇ ਕ੍ਰਾਸ-ਕੋਰ ਵੇਕ ਫੈਂਸ ਬੰਦ ਕਰ ਦਿੰਦਾ ਹੈ।
- ਪਲੇਟਫਾਰਮ ਅਤੇ ਸਮਰੱਥਾ ਅਨੁਸਾਰ ਜਗਾਉਣ ਵਾਲਾ ਪ੍ਰੋਟੋਕੋਲ ਚੁਣੋ: ਕ੍ਰਾਸ-ਥ੍ਰੈੱਡ ਐਂਡਪੁਆਇੰਟ ਬਣਾਉਂਦੇ ਸਮੇਂ `barrier::light_barrier_free()` ਅਤੇ ਸਮਰੱਥਾ ਦੇ ਆਧਾਰ ’ਤੇ ਪ੍ਰੋਟੋਕੋਲ ਨਿਰਧਾਰਤ ਹੁੰਦਾ ਹੈ। Linux ਨੇ ਤੇਜ਼ ਕਰਨ ਵਾਲਾ `membarrier` ਰਜਿਸਟਰ ਕੀਤਾ ਹੈ; Windows ’ਤੇ ਵੱਡੀ ਸਮਰੱਥਾ ਅਤੇ ਅਸੀਮਿਤ ਐਂਡਪੁਆਇੰਟ “ਹੌਟ-ਪਾਥ ਵਿੱਚ ਜ਼ੀਰੋ ਹਾਰਡਵੇਅਰ ਬੈਰੀਅਰ + ਰੁਕੇ ਹੋਏ ਪਾਸੇ ਇੱਕ ਵਾਰ ਪ੍ਰੋਸੈਸ-ਪੱਧਰੀ ਰਿਫ੍ਰੈਸ਼” ਵਾਲੇ ਅਸਮਮਿਤ ਪ੍ਰੋਟੋਕੋਲ ’ਤੇ ਚੱਲਦੇ ਹਨ, ਜਦਕਿ ਛੋਟੀ ਸਮਰੱਥਾ (`cap <= ASYNC_SC_MAX_BOUND`, 256) ਅਤੇ ਬਾਕੀ ਪਲੇਟਫਾਰਮ ਸਮਮਿਤ SC ਬਣਾਈ ਰੱਖਦੇ ਹਨ; `shared::async_sc_bounded` ਵੇਖੋ।
- ਵਿਕਲਪਿਕ ਰੰਨਟਾਈਮ ਇੰਟੀਗ੍ਰੇਸ਼ਨ: `rt` ਚਾਲੂ ਕਰਨ ਨਾਲ, ਸਮ-ਕੋਰ ਵੇਕ 0-ਐਟਮਿਕ LIFO ਕੋਇੰਊ ਵਿੱਚ ਪਾਏ ਜਾਂਦੇ ਹਨ, ਟਾਈਮਆਊਟ 4KB ਟਾਈਮਰ ਵਹੀਲ ਦੁਬਾਰਾ ਵਰਤਦਾ ਹੈ, ਅਤੇ 1Hz ਹੁੱਕ ਨਾਲ ਸੈਗਮੈਂਟਡ ਕੋਇੰਊ ਦੀਆਂ ਖਾਲੀ ਬਲਾਕਾਂ ਮੁੜ-ਸੰਕਲਿਤ ਕੀਤੀਆਂ ਜਾਂਦੀਆਂ ਹਨ।

## ਫੀਚਰ ਗੇਟਿੰਗ

- ਡਿਫਾਲਟ ਬਿਲਡ (ਖਾਲੀ ਫੀਚਰ): ਚੈਨਲ, ਬਲਾਕਿੰਗ ਅਤੇ ਅਸਿੰਕ ਐਂਡਪੁਆਇੰਟ, ਰੂਟ ਚੋਣ, ਵੇਟਿੰਗ ਗਰੁੱਪ, ਵਨ-ਟਾਈਮ ਚੈਨਲ ਅਤੇ ਕਲੋਜ਼ ਬ੍ਰੌਡਕਾਸਟ
- `rt` (ਡਿਫਾਲਟ ਨਹੀਂ): [hio_exec](https://docs.rs/hio_exec) ਨੂੰ ਸ਼ਾਮਲ ਕਰਦਾ ਹੈ; ਅਸਿੰਕ ਐਂਡਪੁਆਇੰਟਾਂ ਲਈ `send_timeout`, `recv_timeout`, ਅਤੇ `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` ਤੇ UI ਵੇਕ-ਗੇਟ ਜੋੜਦਾ ਹੈ
- `spin-stats` (ਡਿਫਾਲਟ ਨਹੀਂ): ਥ੍ਰੈੱਡ-ਲੋਕਲ ਸੈਲੈਕਟਰ ਕਾਊਂਟਰ (`spin_stat::Stats`, `take` ਅਤੇ `record_*`) ਸ਼ਾਮਲ ਕਰਦਾ ਹੈ ਅਤੇ `hio_queue/spin-stats` ਨੂੰ ਫਾਰਵਰਡ ਕਰਦਾ ਹੈ; ਰੂਟਰ ਥ੍ਰੈੱਡ ਅਨੁਸਾਰ ਸਲਾਟ-ਪੜਤਾਲ ਦੀ ਗਿਣਤੀ ਰਿਕਾਰਡ ਕਰਦਾ ਹੈ; ਡਿਫਾਲਟ ਤੌਰ ’ਤੇ ਬੰਦ ਹੋਣ ’ਤੇ ਗਿਣਤੀ ਦਾ ਓਵਰਹੈੱਡ ਜ਼ੀਰੋ ਹੁੰਦਾ ਹੈ

`rt` ਮੋਡੂਲ ਖੁਦ `pub(crate)` ਹੈ, ਬਾਹਰ ਨਹੀਂ ਪੇਸ਼ ਹੁੰਦਾ; ਚਾਲੂ ਕਰਨ 'ਤੇ ਸਿਰਫ਼ ਕਰੇਟ ਰੁੱਟ ਰਾਹੀਂ `TrimSpare` ਐਕਸਪੋਰਟ ਹੁੰਦਾ ਹੈ, UI ਵੇਕ ਗੇਟ `ui_wake` ਮੋਡੂਲ ਅਤੇ `ChanUiGate` ਰਾਹੀਂ ਐਕਸਪੋਰਟ ਹੁੰਦਾ ਹੈ।

ਐਸਿੰਕ ਏਂਡਪੁਆਇੰਟ `rt` ਉੱਤੇ ਨਿਰਭਰ ਨਹੀਂ ਕਰਦੇ: `send`, `recv` ਜ਼ੀਰੋ-ਬਕਸਿੰਗ ਫਿਊਚਰ ਪੈਦਾ ਕਰਦੇ ਹਨ, `send_with_timer`, `recv_with_timer` ਕਿਸੇ ਵੀ ਟਾਈਮਿੰਗ ਫਿਊਚਰ ਨੂੰ ਮੰਨਦੇ ਹਨ।

## ਫਾਈਲ ਵਿਵਸਥਾ

- `src/lib.rs`: ਮੋਡਿਊਲ ਦਰਜਨ, ਏਂਡਪੁਆਇੰਟ ਅਤੇ ਖ਼ਤਾ ਤਰ੍ਹਾਂ ਰੀ-ਐਕਸਪੋਰਟ, ਤੇੜੀ `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` ਸਾਂਝੇ trait।
- `src/error.rs`: ਚੈਨਲ ਆਪਰੇਸ਼ਨ ਅਤੇ ਟਾਈਮਆਊਟ ਖ਼ਤਾ ਤਰ੍ਹਾਂ।
- `src/block_tx.rs`: ਬਲਾਕਿੰਗ ਭੇਜਣ-ਏਂਡ `Tx`, `MTx` ਅਤੇ `WeakTx`।
- `src/block_rx.rs`: ਬਲਾਕਿੰਗ ਮਿਲਣ-ਏਂਡ `Rx`, `MRx`, `WeakRx` ਅਤੇ ਇਟਰੇਟਰ ਵਿਊ।
- `src/async_tx.rs`: ਐਸਿੰਕ ਭੇਜਣ-ਏਂਡ `AsyncTx`, `MAsyncTx` ਅਤੇ ਜ਼ੀਰੋ-ਬਕਸਿੰਗ ਭੇਜਣ ਫਿਊਚਰ `SendFut`।
- `src/async_rx.rs`: ਐਸਿੰਕ ਮਿਲਣ-ਏਂਡ `AsyncRx`, `MAsyncRx` ਅਤੇ ਜ਼ੀਰ
- `src/local.rs`: ਇੱਕੋ-ਥ੍ਰਿੱਡ ਏਂਡਪੁਆਇੰਟ `LocalTx`, `LocalRx` ਅਤੇ `!Send` ਫਿਊਚਰ `LocalSendFut`, `LocalRecvFut`।
- `src/spsc.rs`: ਸਿੰਗਲ-ਪ੍ਰੋਡਿਊਸਰ ਸਿੰਗਲ-ਕੰਜੂਮਰ ਕੰਸਟ੍ਰਕਟਰ, ਤੇੜੀ `Ring`, `One`, `Seg` ਕਿਸਮ ਐਲੀਅਸ।
- `src/mpsc.rs`: ਮਲਟੀ-ਪ੍ਰੋਡਿਊਸਰ ਸਿੰਗਲ-ਕੰਜ਼ਿਊਮਰ ਕੰਸਟ੍ਰਕਟਰ, ਅਤੇ `Ring`, `One`, `Seg`, `SegFifo`, `Null` ਕਿਸਮ ਐਲਿਆਸ।
- `src/mpmc.rs`: ਬਹੁ-ਉਤਪਾਦਕ ਬਹੁ-ਖਪਤਕਾਰ ਕੰਸਟ੍ਰਕਟਰ, ਅਤੇ `Ring`, `One`, `Seg`, `SegFifo`, `Null` ਕਿਸਮਾਂ ਦੇ ਉਪਨਾਮ।
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` ਸਟੈਟਿਕ ਕਿਸਮ ਪਰਿਭਾਸ਼ਾਵਾਂ।
- `src/shared.rs`: `ChanShared` ਕੋਰ, 128-ਬਾਈਟ ਕੈਸ਼ ਲਾਈਨ ਨਾਲ ਕੋਇੰਊ ਅਤੇ ਕੋਲ ਰਿਫਰੈਂਸ ਕਾਊਂਟ ਵੱਖ ਕਰਦਾ ਹੈ।
- `src/wait/`: ਵੇਟ ਰਿਜਿਸਟਰੀ `WaitReg`, ਬਲੋਕਿੰਗ ਨੋਡ `BlockNode`, ਭਵਿੱਖ ਵਿੱਚ ਫਿਕਸ ਕੀਤੇ ਜਾ ਸਕਣ ਵਾਲਾ ਅਸਿੰਕ੍ਰੋਨਸ ਨੋਡ `WaitNode` ਅਤੇ ਇਨਲਾਈਨ `SingleWait`।
- `src/wait_multi.rs`: ਮਲਟੀ-ਵੇਟਰ ਰੈਜਿਸਟਰੀ `MultiWait`।
- `src/select/`: `Select`, `SelectMode`, `SelectToken` ਅਤੇ `SelectRx`, ਅਸਿੰਕ੍ਰੋਨਸ ਐਂਟਰੀ ਅਤੇ ਸਲਾਟ ਅੰਵਿਯਾਪਕ ਸ਼ਾਮਲ।
- `src/typed.rs`: `Select` ਦਾ ਸਮ-ਪ੍ਰਕਾਰ ਟਾਈਪ ਸ਼ੈੱਲ `TypedSelect` ਅਤੇ `TypedToken`, ਟਾਈਪ ਪੈਰਾਮੀਟਰ ਰਾਹੀਂ ਕੰਪਾਈਲ-ਟਾਈਮ 'ਤੇ ਰਿਸੀਵਰ ਨਿਰਧਾਰਤ ਕਰਦਾ ਹੈ।
- `src/sel_state.rs`: `Select` ਅਤੇ `Multiplex` ਦੁਆਰਾ ਸਾਂਝੀ ਨਾ-ਲਾਕਿੰਗ ਅਰਾਈਵਲ ਬਿੱਟਮੈਪ ਅਤੇ ਵੇਟ ਸਟੇਟ।
- `src/mux.rs`: ਵੇਧਨ-ਅਧਾਰਤ ਬੈਚ ਖਾਲੀ ਕਰਨ ਵਾਲਾ `Multiplex`, `Mux` ਅਤੇ `DEFAULT_WEIGHT`।
- `src/oneshot.rs`: ਇਕਸ਼ਾਟ ਚੈਨਲ `OneshotTx`, `OneshotRx` ਅਤੇ ਕੋਰ ਪੂਲ `OneshotPool`।
- `src/null.rs`: ਜ਼ੀਰੋ-ਬਫਰ ਕਲੋਜ਼ ਬ੍ਰਾਡਕਾਸਟ ਕੋਇੰਊ `NullQueue` ਅਤੇ `CloseHandle`।
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` ਅਤੇ `WaitGuard`।
- `src/stream.rs`: ਟਾਈਮਿੰਗ ਰੇਸ ਐਡਜ਼ ਅਤੇ ਦੁਬਾਰਾ ਵਰਤਨਯੋਗ `AsyncStream`, `AsyncSink` ਪੋਲਿੰਗ ਸਟੇਟ।
- `src/rt.rs`: `rt` ਫੀਚਰ ਹੇਠ ਪ੍ਰਾਈਵੇਟ ਮੋਡੂਲ, `TrimSpare` ਅਤੇ ਆਈਡਲ ਬਲਾਕ ਰੀਕਲੇਮ ਹੁੱਕ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, ਸਿਰਫ਼ ਕਰੇਟ ਰੁੱਟ ਰਾਹੀਂ `TrimSpare` ਐਕਸਪੋਰਟ ਹੁੰਦਾ ਹੈ।
- `src/ui_wake.rs`: `rt` ਫੀਚਰ ਅਧੀਨ ਇਕ-ਪਾਸੜ UI ਵੇਕ-ਗੇਟ `ChanUiGate`, ਜੋ [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) ਦੇ `SleepGate` ਨੂੰ ਮੁੜ ਵਰਤਦਾ ਹੈ।
- `src/spin_stat.rs`: `spin-stats` ਫੀਚਰ ਅਧੀਨ ਥ੍ਰੈਡ-ਲੋਕਲ ਚੋਣਕਾਰ ਗਿਣਤੀ ਮਾਡਿਊਲ (`Stats`, `take` ਅਤੇ `record_*`)।
- `examples/basic.rs`: ਬਲਾਕਿੰਗ ਸਲੈਕਸ਼ਨ ਅਤੇ ਬਲਾਕਿੰਗ-ਤੋਂ-ਐਸਿੰਕ ਪਹਿਲਾਂ ਤੱਕ ਦਾ ਪੂਰਾ ਡੈਮੋ।
- `examples/typed_select.rs`: ਇੱਕੋ-ਤਰ੍ਹਾਂ ਚੈਨਲ `TypedSelect` ਲਈ ਬਲਾਕਿੰਗ ਸਲੈਕਸ਼ਨ ਡੈਮੋ।
- `examples/mem_audit.rs`: ਖਾਲੀ ਚੈਨਲ ਦੀ ਰਿਸਾਇੰਟ ਮੈਮੋਰੀ ਮਾਪਦਾ ਹੈ, ਬਣਾਉਣ, ਇੱਕ ਭੇਜਣ ਅਤੇ ਖਾਲੀ ਕਰਨ ਤੋਂ ਬਾਅਦ ਤਿੰਨ ਆਈਟਮਾਂ ਰਿਪੋਰਟ ਕਰਦਾ ਹੈ।

## ਵਰਤੋਂ ਅਤੇ ਇੰਟਰਫੇਸ

ਹੇਠ ਲਿਖਾ ਪੂਰਾ ਉਦਾਹਰਨ `examples/basic.rs` ਨਾਲ ਮੇਲ ਖਾਂਦਾ ਹੈ:

```rust
//! ਬਲਾਕਿੰਗ ਅਤੇ ਐਸਿੰਕ ਮਿਸ਼ਰਤ hio_chan, Select ਸਲੈਕਸ਼ਨ ਅਤੇ rt ਟਾਈਮਆਊਟ ਦਾ ਡੈਮੋ।

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its results to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the example runs the blocking endpoint on real threads"
)]
#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. ਬਲਾਕਿੰਗ MPSC ਅਤੇ ਕ੍ਰਾਸ-OS-ਥ੍ਰਿੱਡ ਮਲਟੀ-ਚੈਨਲ Select।
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a).expect("add");
  let ib = sel.add(&rx_b).expect("add");
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. ਬਲਾਕਿੰਗ ਪ੍ਰੋਡਿਊਸਰ -> ਐਸਿੰਕ hio_exec ਮਿਲਣ-ਏਂਡ, 4KB ਟਾਈਮਰ ਵਹੀਲ ਟਾਈਮਆਊਟ ਨਾਲ।
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, mut arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

ਡੈਮੋ ਦੋ ਲਾਈਨਾਂ ਛਾਪਦਾ ਹੈ: `blocking select received: ["alpha", "beta"]` (ਕ੍ਰਮ ਦੋ ਪ੍ਰੋਡਿਊਸਰ ਥ੍ਰਿੱਡਾਂ ਦੇ ਕ੍ਰਮ 'ਤੇ ਨਿਰਭਰ ਹੈ) ਅਤੇ `hybrid async value: 42`। ਦੂਜਾ ਹਿੱਸਾ `rt` ਫੀਚਰ ਚਾਲੂ ਕਰਨ ਲੋੜੀਂਦਾ ਹੈ।

### ਕੰਸਟ੍ਰਕਟਰ

`hio_chan::spsc`, `mpsc`, `mpmc` ਹੇਠ ਲਿਖੇ ਫੰਕਸ਼ਨ ਐਕਸਪੋਰਟ ਕਰਦੇ ਹਨ:

- `bounded_block(cap)`: ਬਾਊਂਡਡ ਰਿੰਗ, ਬਲਾਕਿੰਗ ਭੇਜਣ-ਏਂਡ ਅਤੇ ਬਲਾਕਿੰਗ ਮਿਲਣ-ਏਂਡ।
- `bounded_async(cap)`: ਬਾਊਂਡਡ ਰਿੰਗ, ਐਸਿੰਕ ਭੇਜਣ-ਏਂਡ ਅਤੇ ਐਸਿੰਕ ਮਿਲਣ-ਏਂਡ।
- `bounded_block_async(cap)`: ਬਾਊਂਡਡ ਰਿੰਗ, ਬਲਾਕਿੰਗ ਭੇਜਣ-ਏਂਡ ਅਤੇ ਐਸਿੰਕ ਮਿਲਣ-ਏਂਡ।
- `bounded_async_block(cap)`: ਬਾਊਂਡਡ ਰਿੰਗ, ਐਸਿੰਕ ਭੇਜਣ-ਏਂਡ ਅਤੇ ਬਲਾਕਿੰਗ ਮਿਲਣ-ਏਂਡ।
- `one_block()`, `one_async()`: ਕੈਪਸਿਟੀ 1 ਦਾ ਹੈਂਡਓਫ ਕੋਇੰਊ।
- `unbounded_block()`, `unbounded_async()`: ਅਨਬਾਊਂਡੇਡ ਸੈਗਮੈਂਟਡ ਕੋਇੰਊ।
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: ਅਨਬਾਊਂਡੇਡ ਸੈਗਮੈਂਟਡ ਕੋਇੰਊ ਦਾ ਗਲੋਬਲ ਫਾਰ-ਫਰਸਟ-ਆਊਟ ਵੇਰੀਐਂਟ (`SegFifo`), ਟਿਕਟ-ਨੰਬਰ ਨਾਲ ਸਾਰੇ ਪ੍ਰੋਡਿਊਸਰਾਂ ਅਤੇ ਹੈਂਡਲ ਥ੍ਰਿੱਡ ਟ੍ਰਾਂਸਫਰ ਬਾਅਦ ਵੀ ਮਿਲਣ-ਕ੍ਰਮ ਯਕੀਨੀ; ਖਰਾਚਾ ਮਲਟੀ-ਪ੍ਰੋਡਿਊਸਰ ਇੱਕੋ ਟਿਕਟ-ਲਾਈਨ ਸਾਂਝੀ ਕਰਦੇ ਹਨ। `mpmc` ਅਤੇ `mpsc` ਦੋਵੇਂ ਪ੍ਰਦਾਨ ਕਰਦੇ ਹਨ।
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` ਅਤੇ `mpsc` ਦੇ ਇੱਕੋ-ਥ੍ਰਿੱਡ ਚੈਨਲ, `LocalTx` ਅਤੇ `LocalRx` ਪ੍ਰਤਿਦਾਨ ਕਰਦੇ ਹਨ।
- `mpsc` ਅਤੇ `mpmc` ਹੋਰ `null_block()`, `null_async()` ਵੀ ਦਿੰਦੇ ਹਨ: ਕਲੋਜ਼ ਬ੍ਰਾਡਕਾਸਟ ਚੈਨਲ, `CloseHandle` ਅਤੇ ਮਿਲਣ-ਏਂਡ ਪ੍ਰਤਿਦਾਨ ਕਰਦੇ ਹਨ।
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` ਅਤੇ `new::<F, S, R>()`: ਕਸਟਮ `Flavor` ਤੋਂ ਐਂਡਪੁਆਇੰਟ ਬਣਾਉਣਾ; `build_sc` ਦੋਵਾਂ ਸਿਰਿਆਂ 'ਤੇ ਵੇਕ ਪ੍ਰੋਟੋਕੋਲ ਲਾਗੂ ਕਰਦਾ ਹੈ।

ਕੰਸਟ੍ਰਕਟਰ ਐਂਡਪੁਆਇੰਟ ਜੋੜੇ ਦੇ ਅਲੀਅਸ ਮੁੱਦਦਾ ਹੈ: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` ਅਤੇ `AsyncBlockPair<F>`; `spsc` ਅਤੇ `mpsc` ਵਿੱਚ ਸਾਥੀ ਥ੍ਰੈਡ ਵਾਲਾ `LocalPair<F>` ਵੀ ਹੈ।

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` ਅਤੇ `mpsc::unbounded_local_async()` ਦਾ `Seg` ਪ੍ਰੋਡਿਊਸਰ-ਥ੍ਰਿੱਡ ਅਨੁਸਾਰ ਲੇਨ-ਵੰਡ ਵਾਲਾ ਅਨਬਾਊਂਡੇਡ ਕੋਇੰਊ ਹੈ: ਇੱਕੋ ਪ੍ਰੋਡਿਊਸਰ ਥ੍ਰਿੱਡ ਵਿੱਚ ਭੇਜਣ ਸਖ਼ਤ ਫਾਰ-ਫਰਸਟ-ਆਊਟ ਹੈ, ਵੱਖ-ਵੱਖ ਪ੍ਰੋਡਿਊਸਰਾਂ ਵਿਚਕਾਰ ਕ੍ਰਮ-ਗਰੰਟੀ ਨਹੀਂ। ਲੇਨ-ਵੰਡ ਥ੍ਰਿੱਡ ਉੱਤੇ ਆਧਾਰਿਤ ਹੈ ਨਾ ਕਿ ਭੇਜਣ ਹੈਂਡਲ ਉੱਤੇ, ਇਸ ਲਈ ਇੱਕ `MTx`, `MAsyncTx` ਹੈਂਡਲ ਦੂਜੇ ਥ੍ਰਿੱਡ 'ਤੇ ਚਲਾਣ ਦੇ ਬਾਅਦ, ਉਹ ਹੈਂਡਲ ਆਪਣੇ ਪੂਰਵ ਸੁਨੇਹੇ ਨਵੇਂ ਥ੍ਰਿੱਡ ਦੇ ਸੁਨੇਹਿਆਂ ਤੋਂ ਬਾਅਦ ਮਿਲ ਸਕਦੇ ਹਨ। ਕ੍ਰਾਸ-ਥ੍ਰਿੱਡ ਟ੍ਰਾਂਸਫਰ ਬਾਅਦ ਵੀ ਇਕਹੈਂਡਲ ਕ੍ਰਮ ਬਣਾਈ ਰੱਖਣਾ ਹੋਵੇ ਤਾਂ ਉਹ ਹੈਂਡਲ ਇੱਕ ਥ੍ਰਿੱਡ ਉੱਤੇ ਟਿੱਕਿਆ ਰਹਿੰਦਾ ਭੇਜੇ ਜਾਂ ਖੁਦ ਸਿੰਕ੍ਰੋਨਾਈਜ਼ ਕਰੇ।

ਗਲੋਬਲ ਕ੍ਰਮ ਲੋੜ ਹੋਵੇ ਤਾਂ `mpsc::unbounded_block_fifo()` ਜਾਂ `mpsc::unbounded_async_fifo()` (`SegFifo`) ਵਰਤੋ: ਇਹ ਇੱਕ-ਟਿਕਟ ਚੇਨ ਰੱਖਦਾ ਹੈ, ਮਿਲਣ-ਏਂਡ ਸਾਰੇ ਪ੍ਰੋਡਿਊਸਰਾਂ ਦੇ ਸੁਨੇਹੇ ਭੇਜਣ-ਕ੍ਰਮ ਵਿੱਚ ਦੇਖਦਾ ਹੈ, ਹੈਂਡਲ ਥ੍ਰਿੱਡ ਟ੍ਰਾਂਸਫਰ ਬਾਅਦ ਵੀ ਕ੍ਰਮ ਨਹੀਂ ਖ਼ਲਲ ਹੁੰਦਾ; ਖਰਾਚਾ ਮਲਟੀ-ਪ੍ਰੋਡਿਊਸਰ ਪ੍ਰਤੀ ਸੁਨੇਹਾ ਇੱਕੋ ਟਿਕਟ ਕੈਸ਼-ਲਾਈਨ ਲਈ ਖੁਸ਼ਕੇਸ਼ੀ ਕਰਦੇ ਹਨ, ਟ੍ਹਰੂਪੁੱਟ ਪ੍ਰੋਡਿਊਸਰ ਗਿਣਤੀ ਨਾਲ ਘਟਦਾ ਹੈ। ਟ੍ਹਰੂਪੁੱਟ ਪਹਿਲਾ ਅਤੇ ਸਿਰਫ਼ ਇੱਕ-ਥ੍ਰਿੱਡ ਕ੍ਰਮ 'ਤੇ ਨਿਰਭਰ ਕਰਦੇ ਹੋਰ ਡਿਫਾਰਲਟ `Seg` ਵਰਤੋ।

`mpmc::unbounded_block()`, `mpmc::unbounded_async()` ਦਾ `Seg` ਵੀ ਪ੍ਰੋਡਿਊਸਰ-ਥ੍ਰਿੱਡ ਅਨੁਸਾਰ ਲੇਨ-ਵੰਡ ਹੈ: 16 ਸੁਤੰਤਰ `MpmcSeg` ਲੇਨਾਂ ਪ੍ਰਤੀ ਵੱਖਰੇ ਮਲਟੀ-ਪ੍ਰੋਡਿਊਸਰ ਅਤੇ ਮਲਟੀ-ਕੰਜੂਮਰ ਸੰਭਾਲਦੀਆਂ ਹਨ, ਕੰਜੂਮਰ ਲੇਨਾਂ ਵਿਚਕਾਰ ਰਾਊਂਡ-ਰੋਬਿਨ ਸਕੈਨ ਕਰਦੇ ਹਨ। ਇੱਕੋ ਪ੍ਰੋਡਿਊਸਰ ਥ੍ਰਿੱਡ ਵਿੱਚ ਫਾਰ-ਫਰਸਟ-ਆਊਟ, ਵੱਖ-ਵੱਖ ਪ੍ਰੋਡਿਊਸਰਾਂ ਵਿਚਕਾਰ ਕ੍ਰਮ-ਹੀਨ; ਹੈਂਡਲ ਥ੍ਰਿੱਡ ਟ੍ਰਾਂਸਫਰ ਦਾ ਪ੍ਰਭਾਵ `mpsc` ਵਰਗਾ ਹੀ ਹੈ। ਇਕਹੈਂਡਲ ਕ੍ਰਾਸ-ਥ੍ਰਿੱਡ ਕ੍ਰਮ ਜਾਂ ਗਲੋਬਲ ਟਿਕਟ ਕ੍ਰਮ ਲੋੜ ਹੋਵੇ ਤਾਂ `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`) ਵਰਤੋ, ਇਹ ਇੱਕੋ `tail`/`head` ਚੇਨ ਉੱਤੇ ਵਾਪਸ ਆਉਂਦਾ ਹੈ, ਖਰਾਚਾ ਸਾਰੇ ਥ੍ਰਿੱਡ ਇੱਕੋ ਟਿਕਟ ਲਾਈਨ ਲਈ ਖੁਸ਼ਕੇਸ਼ੀ ਕਰਦੇ ਹਨ।

ਦੋ ਡਿਫਾਰਲਟ `Seg` ਦੀਆਂ 16 ਲੇਨਾਂ ਆਵਸ਼ਕਤੀ ਅਨੁਸਾਰ ਇੰਸਟਾਲ ਹੁੰਦੀਆਂ ਹਨ, ਪ੍ਰਤੀ ਲੇਨ ਸਿਰਫ਼ 1 / 2 ਸਪਾਰੇ ਬਲਾਕ ਕੈਸ਼ ਕਰਦੀ ਹੈ, ਖਾਲੀ ਚੈਨਲ ਦੀ ਰਿਸਾਇੰਟ ਮੈਮੋਰੀ ਲਗਭਗ 1.2 KB (MPSC) ਅਤੇ 0.9 KB (MPMC), ਇੱਕ-ਲੇਨ `SegFifo` ਲਗਭਗ 2.0 KB ਅਤੇ 1.4 KB (`u64` ਪੇਲੋਡ)। ਅਗਵੱਜ ਲੇਨਾਂ ਸੁਨੇਹਾ ਬਲਾਕ ਵੰਡਦੀਆਂ ਨਹੀਂ, ਪ੍ਰਤੀ ਪ੍ਰੋਡਿਊਸਰ ਲੇਨ ਪਹਿਲੀ ਵਾਰ ਭੇਜਣ 'ਤੇ ਹੀ ਸ਼ੈੱਲ ਇੰਸਟਾਲ ਹੁੰਦੀ ਹੈ ਅਤੇ ਪਹਿਲਾ ਬਲਾਕ ਵੰਡਿਆ ਜਾਂਦਾ ਹੈ (`u64` ਵਿੱਚ ਸ਼ੈੱਲ 512 ਬਾਈਟ, ਬਲਾਕ 2072 / 1024 ਬਾਈਟ); ਕੰਜੂਮਰ `used` ਬਿੱਟਮੈਪ ਨਾਲ ਸਕੈਨ ਕਰਦੇ ਹਨ, ਇੱਕ ਪ੍ਰੋਡਿਊਸਰ ਉੱਚ-ਨੰਬਰ ਲੇਨ 'ਤੇ ਹੋਵੇ ਤਾਂ ਵੀ ਸਿਰਫ਼ ਇੱਕ ਲੇਨ ਚੈੱਕ ਹੁੰਦੀ ਹੈ। ਚੈਨਲ ਬਹੁਤ ਸਾਰੇ ਅਤੇ ਭੇਜਣ-ਥ੍ਰਿੱਡ ਘੱਠ ਹੋਣ ਉੱਤੇ `Ring` ਜਾਂ `SegFifo` ਤਰਜੀਹ ਦਿਓ।

### ਬਲਾਕਿੰਗ ਏਂਡਪੁਆਇੰਟ

`Tx`, `MTx` ਵਿੱਚ `try_send`, `send`, `send_timeout`, `send_batch` ਅਤੇ `send_batch_vec` ਮੌਜੂਦ ਹਨ; `Rx`, `MRx` ਵਿੱਚ `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter` ਮੌਜੂਦ ਹਨ।

ਦੋਵੇਂ ਪਾਸੇ `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` ਸਟੇਟ ਯੂਐਨਰੀ ਹਨ, `into_async` ਐਸਿੰਕ ਏਂਡਪੁਆਇੰਟ ਵਿੱਚ ਬਦਲਦਾ ਹੈ। `MTx`, `MRx` ਦਾ `downgrade` `WeakTx`, `WeakRx` ਦਿੰਦਾ ਹੈ, ਵਕ ਹੈਂਡਲ ਚੈਨਲ ਦੀ ਮਿਆਦ ਨਹੀਂ ਵਧਾਉਂਦਾ।

### ਐਸਿੰਕ ਏਂਡਪੁਆਇੰਟ

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` ਵਿੱਚ `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, ਅਤੇ `send_with_timer`, `recv_with_timer` ਮੌਜੂਦ ਹਨ। `rt` ਚਾਲੂ ਕਰਨ 'ਤੇ `send_timeout`, `recv_timeout`, `bind_ui_wake` ਅਤੇ `register_reclaim` ਵੀ ਮਿਲਦੇ ਹਨ। `MAsyncTx`, `MAsyncRx` ਦਾ `downgrade` `WeakAsyncTx`, `WeakAsyncRx` ਦਿੰਦਾ ਹੈ, ਡੂੰਧਲੇ ਹੈਂਡਲ ਚੈਨਲ ਦੀ ਆਮਦਨੀ ਨਹੀਂ ਵਧਾਉਂਦੇ।

`AsyncTx`, `AsyncRx` ਇੱਕੋ ਉਡੀਕ-ਸਲਾਟ ਰਜਿਸਟਰੀ ਵਰਤਦੇ ਹਨ; `send`, `recv` ਅਤੇ ਉਨ੍ਹਾਂ ਦੇ ਟਾਈਮਿੰਗ ਰੂਪ `&mut self` ਨੂੰ ਵਿਸ਼ੇਸ਼ ਤੌਰ ’ਤੇ ਬੋਰੋ ਕਰਦੇ ਹਨ, ਇਸ ਲਈ ਇੱਕੋ ਐਂਡਪੁਆਇੰਟ ’ਤੇ ਕੇਵਲ ਇੱਕ ਲਟਕਦਾ future ਹੀ ਰਹਿ ਸਕਦਾ ਹੈ; `MAsyncTx`, `MAsyncRx` ਬਹੁ-ਉਡੀਕੀਆਂ ਵਾਲੀ ਰਜਿਸਟਰੀ ਵਰਤਦੇ ਹਨ, ਫਿਰ ਵੀ `&self` ਰਹਿੰਦੇ ਹਨ, ਸਮਕਾਲੀ ਉਡੀਕ ਦੀ ਆਗਿਆ ਦਿੰਦੇ ਹਨ।

`AsyncStream`, `AsyncSink` ਨਿਰਮਾਣ ਵੇਲੇ ਕ੍ਰਮਵਾਰ `AsyncRx`, `AsyncTx` ਨੂੰ ਵਿਸ਼ੇਸ਼ ਤੌਰ ’ਤੇ ਬੋਰੋ ਕਰਦੇ ਹਨ（`new(&mut rx)`, `new(&mut tx)`）, ਪੋਲਿੰਗ ਦੌਰਾਂ ਵਿਚਕਾਰ future ਦੀ ਸਥਿਤੀ ਸੰਭਾਲ ਕੇ ਰੱਖਦੇ ਹਨ, ਤਾਂ ਜੋ select ਲੂਪ ਉਨ੍ਹਾਂ ਨੂੰ ਵਾਰ-ਵਾਰ ਪੋਲ ਕਰਕੇ ਭੇਜਣ-ਪ੍ਰਾਪਤ ਕਰ ਸਕੇ।

### ਇੱਕੋ-ਥ੍ਰਿੱਡ ਚੈਨਲ

ਜਦੋਂ ਦੋਵੇਂ ਐਂਡਪੁਆਇੰਟ ਸ਼ੇਸੇ ਥ੍ਰੇਡ ਵਿੱਚ ਵਰਤੋਂ ਹੋ ਰਹੇ ਹੋਣ, ਤਾਂ ਵੇਕਅੱਪ ਪ੍ਰੋਟੋਕੋਲ ਦੇ ਫੈਂਸ ਸਿਰਫ਼ ਕੋਸਟ ਹੀ ਹੁੰਦੇ ਹਨ। `spsc::bounded_local_async`, `mpsc::bounded_local_async` ਆਦਿ ਕੰਸਟਰਕਟਰ `LocalTx`, `LocalRx` ਰਿਟਰਨ ਕਰਦੇ ਹਨ, ਜਿਨ੍ਹਾਂ ਦਾ `PhantomData<Rc<()>>` ਐਂਡਪੁਆਇੰਟ ਅਤੇ `send`, `recv` ਦੁਆਰਾ ਪੈਦਾ ਹੋਏ ਫਿਊਜ਼ਰ ਦੋਵੇਂ `!Send` ਬਣਾਉਂਦਾ ਹੈ, ਕੰਪਾਈਲਰ ਕ੍ਰਾਸ-ਥ੍ਰੇਡ ਮੋਵ ਮਨਾ ਕਰ ਦਿੰਦਾ ਹੈ, ਅਤੇ ਕਰਨਲ ਇਸ ਦੇ ਅਧਾਰ 'ਤੇ `sc_fence`, `light_barrier` ਅਤੇ ਪਾਰਕਿੰਗ-ਏਜ ਫੈਂਸ ਸਕਿੱਪ ਕਰ ਦਿੰਦਾ ਹੈ।

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// ਇੱਕੋ ਥ੍ਰਿੱਡ ਵਿੱਚ ਸਿੱਧਾ ਗੈਰ-ਬਲਾਕਿੰਗ ਭੇਜਣ-ਮਿਲਣ, ਬਦਲਾਅ-ਬਦਲਾਅ ਕਰਦੇ ਵੇਲੇ ਕਦੇ ਸਸਪੈਂਡ ਨਹੀਂ ਹੁੰਦਾ।
tx.try_send(1).expect("ਖਾਲੀ ਥਾਂ ਹੈ");
assert_eq!(rx.try_recv().expect("ਕੋਇੰਊ ਵਿੱਚ ਪਾਇਆ ਗਿਆ"), 1);

// ਰਿੰਗ ਭਰਿਆ ਹੋਣ ਉੱਤੇ send ਫਿਊਚਰ ਵੇਕ ਧਰਜ ਕਰਦਾ ਹੈ, ਇੱਕੋ ਥ੍ਰਿੱਡ ਦੇ ਵਿਰੋਧੀ ਪਾਸੇ ਦੇ ਆਊਟ-ਕੋਇੰਊ ਲਈ ਉਡੀਕਦਾ ਹੈ।
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ `try_send`, `send`, `try_send_batch` ਅਤੇ ਸਟੇਟ ਯੂਐਨਰੀ, `LocalRx` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ `try_recv`, `recv`, `try_recv_batch` ਅਤੇ ਸਟੇਟ ਯੂਐਨਰੀ। `mpsc` ਦਾ `LocalTx` ਇੱਕੋ ਥ੍ਰਿੱਡ ਵਿੱਚ `clone` ਹੋ ਸਕਦਾ ਹੈ, `spsc` ਦਾ ਨਹੀਂ।

ਇੱਕੋ-ਥ੍ਰਿੱਡ ਏਂਡਪੁਆਇੰਟ ਬਲਾਕਿੰਗ ਭੇਜਣ-ਮਿਲਣ, `into_blocking`, ਵਕ ਹੈਂਡਲ, `Select` ਧਰਜ ਅਤੇ `register_reclaim` ਨਹੀਂ ਦਿੰਦੇ: ਇਹ ਇੰਟਰਫੇਸ ਕੋਰ ਨੂੰ ਦੂਜੇ ਥ੍ਰਿੱਡ ਦੇ ਸੌਂਪਦੇ ਹਨ ਜਾਂ ਕ੍ਰਾਸ-ਥ੍ਰਿੱਡ ਸਿੰਭੂ ਬਣਾਉਂਦੇ ਹਨ, ਜੋ ਫੈਂਸ-ਮੁਕਤ ਮੁਢਲੇ ਸ਼ਰਤ ਨਾਲ ਟਕਰਾਉਂਦਾ ਹੈ।

### ਵੇਕ ਪ੍ਰੋਟੋਕੋਲ

ਥ੍ਰੈੱਡਾਂ ਵਿਚਕਾਰ ਐਂਡਪੁਆਇੰਟਾਂ ਲਈ Dekker ਕਿਨਾਰੇ ਬੰਦ ਕਰਨ ਦੇ ਦੋ ਰਸਤੇ ਹਨ; ਨਿਰਮਾਣ ਵੇਲੇ ਪਲੇਟਫਾਰਮ ਅਤੇ ਸਮਰੱਥਾ ਦੇ ਆਧਾਰ ’ਤੇ ਦੋ ਵਿੱਚੋਂ ਇੱਕ ਚੁਣਿਆ ਜਾਂਦਾ ਹੈ（`shared::async_sc` / `shared::async_sc_bounded`; ਬਲਾਕਿੰਗ ਅਤੇ ਅਸਿੰਕਰਨਸ ਐਂਡਪੁਆਇੰਟ ਇੱਕੋ ਨਿਯਮ ਦੀ ਪਾਲਣਾ ਕਰਦੇ ਹਨ, ਕੇਵਲ ਮਿਸ਼ਰਤ ਨਿਰਮਾਣ ਬਲਾਕਿੰਗ ਐਂਡ ਨੂੰ ਅਸਮਮਿਤ ਵਾਲੇ ਰਸਤੇ ’ਤੇ ਸਥਿਰ ਕਰਦਾ ਹੈ）:

- ਅਸਮੈਟ੍ਰਿਕ: ਹਾਟ ਪਾਥ 'ਤੇ ਪ੍ਰੋਡਿਊਸਰ ਸਿਰਫ਼ `light_barrier` ਕਰਦਾ ਹੈ, Linux ਉੱਤੇ `MEMBARRIER_CMD_PRIVATE_EXPEDITED` ਧਰਜ ਹੋਇਆ (ਜਾਂ Windows) ਹੋਵੇ ਤਾਂ ਇਹ `compiler_fence` ਹੈ, ਮਤਲਬ ਪ੍ਰਤੀ-ਸੁਨੇਹਾ ਜ਼ੀਰੋ ਹਾਰਡਵੇਅਰ ਫੈਂਸ; ਪਾਰਕ ਪਾਸੇ ਇੱਕ ਵਾਰ ਪ੍ਰੋਸੈਸ-ਪੱਧਰੀ `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`)।
- ਸਮਮਿਤਿਕ SC: ਦੋਵੇਂ ਪਾਸੇ ਪ੍ਰਕਾਸ਼ਨ ਅਤੇ ਪ੍ਰੋਬ ਦੇ ਵਿਚਕਾਰ ਪ੍ਰਤੀ ਇੱਕ ਵਾਰ `fence(SeqCst)` ਚਲਾਉਂਦੇ ਹਨ, ਪ੍ਰਤੀ-ਸੁਨੇਹਾ ਲਗਭਗ 7.5 ns, ਪਰ ਪਾਰਕ ਨੂੰ ਪ੍ਰੋਸੈਸ-ਪੱਧਰੀ ਰਿਫ੍ਰੈਸ਼ ਦੀ ਲੋੜ ਨਹੀਂ।

ਅਸਮਮਿਤੀ ਯੋਜਨਾ ਹਰ ਸੁਨੇਹੇ ਵਿੱਚ ਦੋ ਬਾਰੀਕੇਡ ਬੱਚਦੀ ਹੈ, ਖਰਚਾ ਸਿਰਫ਼ ਅਸਲੀ ਰੁਕਾਵਟ ਦੇ ਸਮੇਂ ਹੀ ਪੈਂਦਾ ਹੈ। ਰੁਕਾਵਟ ਦਰ ਘੱਟ ਹੋਵੇ ਤਾਂ ਇਹ ਤੇਜ਼ੀ ਨਾਲ ਚਲਦੀ ਹੈ (ਥਰੂਪੁੱਟ ਸਿਨਾਰੀਆ −25% −44%), ਪਰ ਰੁਕਾਵਟ ਘਣ ਹੋਵੇ ਤਾਂ ਉਲਟਾ 1.5–1.6 ਗੁਣਾ ਹਾਰਦੀ ਹੈ (ਕਾਪੈਸਿਟੀ 1 ਦਾ ਪਿੰਗ-ਪਾਂਗ ਢੰਗ)। ਇਸ ਲਈ ਬਾਊਂਡਿਡ ਐਂਡਪੁਆਇੰਟਾਂ ਲਈ ਡਿਫੌਲਟ ਮੁੱਲ: `cap <= ASYNC_SC_MAX_BOUND` (256) 'ਤੇ SC ਚਲਦਾ ਹੈ, `cap > 256` ਅਤੇ ਅਨਬਾਊਂਡਿਡ ਐਂਡਪੁਆਇੰਟਾਂ ਲਈ ਪਲੇਟਫਾਰਮ ਦੇ ਡਿਫੌਲਟ ਅਸਮਮਿਤੀ ਪ੍ਰੋਟੋਕੋਲ ਚਲਦਾ ਹੈ; `Multiplex` ਹਰ ਸਟ੍ਰੀਮ ਆਪਣੀ ਕਾਪੈਸਿਟੀ ਅਨੁਸਾਰ ਪਾਸਾ ਚੁਣਦੀ ਹੈ। `chan/rt_*_park` ਸਿਨਾਰੀਆਵਾਂ ਵਿੱਚ `_asym` ਤੁਲਨਾਤਮਕ ਪਾਠ ਅਤੇ `chan/rt_*_b100` ਸਿਨਾਰੀਆਵਾਂ ਵਿੱਚ `_sc` ਤੁਲਨਾਤਮਕ ਪਾਠ ਹੁੰਦਾ ਹੈ, `./tool/benchGuard.js` ਉਨ੍ਹਾਂ ਦੇ ਮੱਧਮ ਅਨੁਪਾਤ ਨਾਲ ਇਸ ਨਿਯਮ ਦੀਆਂ ਦੋਵਾਂ ਸਿਰਿਆਂ ਨੂੰ ਬਰਕਰਾਰ ਰੱਖਦਾ ਹੈ।

### ਸਲੈਕਸ਼ਨ

`Select::new(mode)` ਇੱਕ ਸਿਲੈਕਟਰ ਬਣਾਉਂਦਾ ਹੈ; `add` ਇੱਕ `Result<usize, SelectError>` ਵਾਪਸ ਕਰਦਾ ਹੈ, ਸਫਲਤਾ ਦੀ ਸਥਿਤੀ ਵਿੱਚ ਸਲਾਟ ਨੰਬਰ ਸ਼ਾਮਲ ਹੁੰਦਾ ਹੈ; `remove` ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਰੱਦ ਕਰਦਾ ਹੈ, `active_cnt` ਰਜਿਸਟਰਡ ਚੈਨਲਾਂ ਦੀ ਗਿਣਤੀ ਰੱਖਦਾ ਹੈ। ਇੱਕੋ ਰਿਸੀਵ ਐਂਡਪੁਆਇੰਟ ਸਿਲੈਕਟਰ ਵਿੱਚ ਵੱਧ ਤੋਂ ਵੱਧ ਇੱਕ ਸਲਾਟ ਰੱਖ ਸਕਦਾ ਹੈ; ਇੱਕ-ਉਡੀਕੀਆਂ ਵਾਲੇ（SPSC/MPSC）ਰਿਸੀਵ ਐਂਡਪੁਆਇੰਟ ਨੂੰ ਇੱਕੋ ਸਮੇਂ ਕੇਵਲ ਇੱਕ ਸਿਲੈਕਟਰ ਨਾਲ ਹੀ ਬੰਡਲ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ; ਕਿਸੇ ਵੀ ਨਿਯਮ ਦੀ ਉਲੰਘਣਾ ’ਤੇ `SelectError::AlreadySelected` ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ ਅਤੇ ਪਹਿਲਾਂ ਦਾ ਬੰਡਲਿੰਗ ਬਰਕਰਾਰ ਰਹਿੰਦਾ ਹੈ। ਬਹੁ-ਉਡੀਕੀਆਂ ਵਾਲੇ（MPMC）ਰਿਸੀਵ ਐਂਡਪੁਆਇੰਟ ਨੂੰ ਕਈ ਸਿਲੈਕਟਰ ਸਾਂਝੇ ਕਰ ਸਕਦੇ ਹਨ। ਸਿਲੈਕਟਰ ਵੱਧ ਤੋਂ ਵੱਧ `sel_state::SLOT_CAP` ਸਲਾਟ ਰਜਿਸਟਰ ਕਰ ਸਕਦਾ ਹੈ; ਇਸ ਹੱਦ ਤੋਂ ਵੱਧ ਹੋਣ ’ਤੇ `add` ਨੇ `SelectError::Full` ਵਾਪਸ ਕਰਦਾ ਹੈ; ਅਸਵੀਕਾਰ ਕੀਤੇ `add` ਨਾਲ ਰੈਡੀ ਬਿਟਮੈਪ ਨਹੀਂ ਬਦਲਦਾ, ਅਤੇ ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਦੀ ਲਾਗਤ ਪਹਿਲਾਂ ਤੋਂ ਰਜਿਸਟਰਡ ਚੈਨਲਾਂ ਦੀ ਗਿਣਤੀ ’ਤੇ ਨਿਰਭਰ ਨਹੀਂ ਕਰਦੀ।

ਬਲਾਕਿੰਗ ਵੇਟ `try_select`, `select`, `select_timeout` ਵਰਤਦਾ ਹੈ; ਐਸਿੰਕ ਵੇਟ `select_async`, `select_with_timer` ਵਰਤਦਾ ਹੈ, `select_timeout_async` `rt` ਹੇਠ ਟਾਈਮਰ ਵਹੀਲ ਦੁਬਾਰਾ ਵਰਤਦਾ ਹੈ। `SelectMode` ਦੇ `Rr`, `Rand`, `Bias` ਮਲਟੀ-ਚੈਨਲ ਇੱਕੋ ਵੇਲੇ ਟਿੱਕ ਜਾਣ ਉੱਤੇ ਸਕੈਨ ਕ੍ਰਮ ਨਿਰਧਾਰਿਤ ਕਰਦੇ ਹਨ।

`SelectToken::slot_idx` ਸਲਾਟ-ਨੰਬਰ ਪੜ੍ਹਦਾ ਹੈ, `recv` ਨਿਰਦਿਸ਼ਟ ਮਿਲਣ-ਏਂਡ ਤੋਂ ਸੁਨੇਹਾ ਕੱਢਦਾ ਹੈ; ਟੋਕਨ ਖਪਤ ਹੋਣ ਪਹਿਲਾਂ ਦਿਸਪੋਜ਼ਲ ਹੋਣ ਉੱਤੇ ਪਹਿਲਾਂ-ਭਰੇ ਸਲਾਟ ਛੱਡ ਦਿੰਦਾ ਹੈ।

`state` ਉਹ `sel_state::SelState` ਵਾਪਸ ਕਰਦਾ ਹੈ ਜੋ ਸਿਲੈਕਟਰ ਅਤੇ ਹਰ ਚੈਨਲ ਸਾਂਝੇ ਕਰਦੇ ਹਨ; ਹੋਰ ਥ੍ਰੈੱਡ ਇਸ ਦੀ ਵਰਤੋਂ ਉਡੀਕ ਦੀ ਸਥਿਤੀ ਦੇਖਣ ਲਈ ਕਰ ਸਕਦੇ ਹਨ（`is_waiting_sc`）, ਕਿਉਂਕਿ ਸਿਲੈਕਟਰ ਆਪਣੇ ਆਪ ਥ੍ਰੈੱਡਾਂ ਵਿਚਕਾਰ ਸਾਂਝਾ ਨਹੀਂ ਹੁੰਦਾ।

ਕਈ ਰਿਸੀਵਰ ਦੀ ਕਿਸਮ ਇੱਕੋ ਹੋਣ 'ਤੇ `TypedSelect` ਵਰਤਿਆ ਜਾ ਸਕਦਾ ਹੈ: ਇਹ ਸਿਗਨੇਚਰ ਵਿੱਚ ਰਿਸੀਵਰ ਦੀ ਕਿਸਮ ਨਿਰਧਾਰਤ ਕਰਦਾ ਹੈ, ਰਨਟਾਈਮ 'ਤੇ ਇਹ `SelectMode::Rr` ਵਾਲਾ `Select` ਹੀ ਹੁੰਦਾ ਹੈ, ਸਲਾਟ, ਬਿੱਟਮੈਪ, ਸਮ-ਕਿਸਮ ਸਕੈਨ ਅਤੇ ਜਗਾਉਣ ਪ੍ਰੋਟੋਕੋਲ ਪੂਰੀ ਤਰ੍ਹਾਂ ਇੱਕੋ ਜਿਹੇ ਹਨ; ਕਿਸਮ ਪੈਰਾਮੀਟਰ ਸਿਰਫ਼ ਕੰਪਾਈਲ ਸਮੇਂ 'ਤੇ ਵੱਖਰੀ ਕਿਸਮ ਦੇ ਰਿਸੀਵਰਾਂ ਨੂੰ ਰੱਦ ਕਰਨ ਦਾ ਜ਼ਿੰਮਾ ਲੈਂਦਾ ਹੈ। ਇੰਟਰਫੇਸ `Select` ਵਰਗਾ ਹੀ ਹੈ: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`, `rt` ਅਧੀਨ ਹੋਰ `select_timeout_async` ਵੀ ਹੈ। `TypedToken::slot_idx` ਸਲਾਟ ਦੱਸਦਾ ਹੈ, `recv(&R)` ਸੁਨੇਹਾ ਕੱਢਦਾ ਹੈ।

ਹੇਠ ਲਿਖਾ ਡੈਮੋ `examples/typed_select.rs` ਨਾਲ ਮੇਲ ਖਾਂਦਾ ਹੈ:

```rust
//! ਇੱਕੋ ਕਿਸਮ ਦੇ ਚੈਨਲਾਂ ’ਤੇ ਕਿਸਮ-ਸਥਿਰ `TypedSelect` ਦੀ ਵਰਤੋਂ ਦਾ ਪ੍ਰਦਰਸ਼ਨ।

use hio_chan::{TypedSelect, mpsc};

fn main() {
  let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
  let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
  let rx_li = [rx0, rx1];

  let mut sel = TypedSelect::new();
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }

  tx0.send(1).expect("send on first ring");
  tx1.send(2).expect("send on second ring");

  let mut sum = 0;
  for _ in 0..2 {
    let tok = sel.select().expect("one item per ring");
    let idx = tok.slot_idx();
    sum += tok.recv(&rx_li[idx]);
  }
  assert_eq!(sum, 3);
}
```

`Multiplex::new()` ਸਮਰੂਪ ਮਲਟੀ-ਸਟ੍ਰੀਮ ਮਕਸ਼ਰ ਬਣਾਉਂਦਾ ਹੈ, `bounded_tx`, `bounded_tx_with_weight` ਭੇਜਣ-ਏਂਡ ਲੱਗਾਉਂਦੇ ਹਨ ਅਤੇ `MTx` ਪ੍ਰਤਿਦਾਨ ਕਰਦੇ ਹਨ। ਬਲਾਕਿੰਗ ਖਾਲੀ ਕਰਨ ਲਈ `try_recv`, `recv`, `recv_timeout` ਵਰਤੋ, ਐਸਿੰਕ ਖਾਲੀ ਕਰਨ ਲਈ `recv_async`, `recv_with_timer`, `recv_timeout_async` `rt` ਹੇਠ ਟਾਈਮਰ ਵਹੀਲ ਦੁਬਾਰਾ ਵਰਤਦਾ ਹੈ। ਪ੍ਰਤੀ ਚੈਨਲ ਪ੍ਰਤੀ-ਰਾਊਂਡ ਵੱਧ ਤੋਂ ਵੱਧ ਵੇਧਨ-ਬਰਾਬਰ ਸੁਨੇਹੇ ਖਾਲੀ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, `DEFAULT_WEIGHT` 128 ਹੈ।

### ਇਕਸ਼ਾਟ ਚੈਨਲ

`oneshot::channel()` `(OneshotTx, OneshotRx)` ਵਾਪਸ ਕਰਦਾ ਹੈ। ਭੇਜਣ ਵਾਲਾ ਸਿਰਾ `send(self, val)` ਸਿਰਫ਼ ਇੱਕ ਵਾਰ ਹੀ ਕਾਲ ਕਰ ਸਕਦਾ ਹੈ; ਰਿਸੀਵ ਕਰਨ ਵਾਲਾ ਸਿਰਾ `try_recv`, `recv`, `recv_timeout` ਨਾਲ ਬਲਾਕਿੰਗ ਪੜ੍ਹਦਾ ਹੈ, ਜਾਂ ਸਿੱਧਾ `Future` ਵਜੋਂ ਵਰਤਿਆ ਜਾ ਸਕਦਾ ਹੈ ਜਾਂ `recv_with_timer` ਕਾਲ ਕਰਕੇ ਅਸਿੰਕ੍ਰੋਨਸ ਉਡੀਕ ਕਰ ਸਕਦਾ ਹੈ; `rt` ਚਾਲੂ ਕਰਨ 'ਤੇ `recv_timeout_async` ਅਤੇ `bind_ui_wake` ਉਪਲਬਧ ਹੁੰਦੇ ਹਨ।

`OneshotPool::new(cap)` ਵੱਧ ਤੋਂ ਵੱਧ `cap` ਕੋਰ ਕੈਸ਼ ਕਰਦਾ ਹੈ, `channel()` ਲੈਂਦਾ ਹੈ ਅਤੇ ਪੂਰਾ ਹੋਣ 'ਤੇ ਮੁੜ ਪਾਉਂਦਾ ਹੈ, ਬਾਅਦ ਦੀਆਂ ਅਰਜ਼ਾਂ ਕੈਸ਼ ਕੀਤੇ ਕੋਰ ਦੁਬਾਰਾ ਵਰਤਣ 'ਤੇ ਤਰਜੀਹ ਦਿੰਦੀਆਂ ਹਨ।

### ਕਲੋਜ਼ ਬ੍ਰਾਡਕਾਸਟ

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` `CloseHandle` ਅਤੇ ਮਿਲਣ-ਏਂਡ ਪ੍ਰਤਿਦਾਨ ਕਰਦੇ ਹਨ।

`CloseHandle` ਨੂੰ ਕਲੋਨ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ; `tx_cnt` ਬਾਕੀ ਹੈਂਡਲਾਂ ਦੀ ਗਿਣਤੀ ਵਾਪਸ ਕਰਦਾ ਹੈ; `close` ਮੌਜੂਦਾ ਹੈਂਡਲ ਨੂੰ ਸਪਸ਼ਟ ਤੌਰ ’ਤੇ ਖਪਤ ਕਰਦਾ ਹੈ; ਸੈਂਡਰ ਹੈਂਡਲ ਦਾ `is_closed` ਦੱਸਦਾ ਹੈ ਕਿ ਕੀ ਸਾਰੇ ਰਿਸੀਵ ਐਂਡਪੁਆਇੰਟ ਬਾਹਰ ਹੋ ਚੁੱਕੇ ਹਨ। ਆਖ਼ਰੀ ਹੈਂਡਲ ਛੱਡੇ ਜਾਣ ’ਤੇ, ਰਿਸੀਵ ਐਂਡਪੁਆਇੰਟ ਦਾ `recv` ਬੰਦ ਹੋਣ ਦੀ ਗਲਤੀ ਵਾਪਸ ਕਰਦਾ ਹੈ।

### ਵੇਟ ਗਰੁੱਪ

`WaitGroup::new`, `with_data`, `with_threshold` ਵੇਟ ਗਰੁੱਪ ਬਣਾਉਂਦੇ ਹਨ; `guard` `WaitGuard` ਬਣਾਉਂਦਾ ਹੈ, ਗਾਰਡ ਦੇ ਨਸ਼ਟ ਹੋਣ ਸਮੇਂ ਗਿਣਤੀ ਇੱਕ ਘਟ ਜਾਂਦੀ ਹੈ; `set_threshold` ਜਗਾਉਣ ਦੀ ਥ੍ਰੈਸ਼ਹੋਲਡ ਨੂੰ ਗਤੀਸ਼ੀਲ ਢੰਗ ਨਾਲ ਸਮਾਯੋਜਿਤ ਕਰਦਾ ਹੈ; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` ਪੁੱਛਗਿੱਛ ਅਤੇ ਉਡੀਕ ਲਈ, `rt` ਚਾਲੂ ਕਰਨ 'ਤੇ ਹੋਰ `bind_ui_wake` ਵੀ ਹੈ।

`InlineWaitGroup` ਕੰਸਟੈਂਟ ਜੈਨੇਰਿਕ ਨਾਲ ਥ੍ਰੈਸ਼ਹੋਲ ਦਿੰਦਾ ਹੈ, `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, ਖੁਦ ਸਟ੍ਰਕਚਰ ਵਿੱਚ ਇਨਬੈਡ ਹੋ ਸਕਦਾ ਹੈ।

### ਮੈਮੋਰੀ ਮਾਪ

`examples/mem_audit.rs` ਗਿਣਤੀ ਵਾਲਾ ਐਲਾਕੇਟਰ ਲਗਾਉਂਦਾ ਹੈ, ਪ੍ਰਤੀ ਚੈਨਲ ਤਿੰਨ ਸਟੈੱਟਸ ਹੀਪ-ਵੰਡ ਘਟਨਾਵਾਂ ਛਾਪਦਾ ਹੈ: ਬਣਾਉਣ ਤੋਂ ਬਾਅਦ, ਇੱਕ ਸੁਨੇਹਾ ਭੇਜਣ ਤੋਂ ਬਾਅਦ, ਅਤੇ ਖਾਲੀ ਕਰਨ ਬਾਅਦ ਹੋਲਡ ਕੀਤੇ ਸਪਾਰੇ ਬਲਾਕ।

```sh
cargo run -p hio_chan --example mem_audit
```

ਇਨਲਾਈਨ ਹਿੱਸਾ ਆਡ `size_of` ਨਾਲ ਵੱਖਰਾ ਛਾਪਿਆ ਜਾਂਦਾ ਹੈ। ਬਾਊਂਡਡ ਰਿੰਗ ਅਤੇ ਸੁਨੇਹਾ ਬਲਾਕ ਹੀਪ ਹਿੱਸੇ ਦਾ ਧਿਆਨ ਰੱਖਦੇ ਹਨ, ਹੈਂਡਲ ਅਤੇ ਲੇਨ-ਵੰਡ ਐਰੇ ਇਨਲਾਈਨ ਹਿੱਸੇ ਦਾ ਧਿਆਨ ਰੱਖਦੇ ਹਨ।

### ਸਾਂਝੇ ਆਪਰੇਸ਼ਨ ਅਤੇ ਖ਼ਤੇ

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` ਜੈਨੇਰਿਕ ਕੋਡ ਨੂੰ ਇੱਕੋ ਢੰਗ ਨਾਲ ਇੱਕੋ-ਤਰ੍ਹਾਂ ਦੇ ਏਂਡਪੁਆਇੰਟ ਸੰਭਾਲਨ ਦੇ ਦਿੰਦੇ ਹਨ।

ਖ਼ਤੇ ਆਪਰੇਸ਼ਨ ਅਨੁਸਾਰ ਵੱਖ ਹੁੰਦੇ ਹਨ: `TrySendErr` ਵਿੱਚ `Full`, `Closed`, `SendErr` ਮਿਲਣ-ਏਂਡ ਸਾਰੇ ਬੰਦ ਦਰਸਾਉਂਦਾ ਹੈ, `SendTimeoutErr` ਵਿੱਚ `Timeout`, `Closed`, `TryRecvErr` ਵਿੱਚ `Empty`, `Closed`, `RecvErr` ਭੇਜਣ-ਏਂਡ ਸਾਰੇ ਬੰਦ ਦਰਸਾਉਂਦਾ ਹੈ, `RecvTimeoutErr` ਵਿੱਚ `Timeout`, `Closed`। ਭੇਜਣ-ਅਸਫਲ ਖ਼ਤੇ ਸਾਰੇ `into_inner` ਰਾਹੀਂ ਸੁਨੇਹਾ ਵਾਪਸ ਲੈ ਸਕਦੇ ਹਨ।

## ਪ੍ਰਗਤੀ ਮੁਲਾਂਕਣ ਵੇਰਵਾ

${ ./bench/detail.md }
