# hio_exec

hio ਦਾ single-core scheduling kernel. ਇੱਕ operating system ਥਰਿੱਡ ਇੱਕ execution core ਨੂੰ exclusive ਹਿੱਸੇ ਵਜੋਂ ਰੱਖਦਾ ਹੈ; task, ready queue, time wheel ਅਤੇ blocking pool ਸਾਰੇ ਉਸ ਥਰਿੱਡ ਦੇ ਹੁੰਦੇ ਹਨ, scheduling hot path ਵਿੱਚ ਕੋਈ lock ਨਹੀਂ ਲੱਗਦਾ ਅਤੇ ਕੋਈ atomic instruction ਨਹੀਂ ਭੇਜੀ ਜਾਂਦੀ.

ਇਹ ਉੱਪਰਲੇ ਪੱਧਰ ਨੂੰ ਤਿੰਨ ਕੰਮ ਦੇਂਦਾ ਹੈ: ਟਾਸਕ ਬਣਾ ਕੇ ਜਾਗਾਉਣਾ, ਡੈਡਲਾਈਨ ਮੁਤਾਬਕ ਟਾਸਕ ਜਾਗਾਉਣਾ, ਅਤੇ ਬਲਾਕਿੰਗ ਕਾਲਾਂ ਨੂੰ ਕੋਰ-ਬਾਹਰ ਥ੍ਰੇਡਾਂ 'ਤੇ ਛੱਡਣਾ। ਕੰਪਲੀਸ਼ਨ ਈਵੈਂਟ ਬੁਲਾਉਣ ਵਾਲੇ ਡ੍ਰਾਈਵਰ ਵੱਲੋਂ ਭੇਜੇ ਜਾਂਦੇ ਹਨ, ਇਸ ਲਈ ਇੱਕੋ ਕਰਨਲ ਫਿਲਾਂ ਪਲਾਟਫਾਰਮ ਡ੍ਰਾਈਵਰ 'ਤੇ ਵੀ ਚੱਲ ਸਕਦਾ ਹੈ ਅਤੇ ਪ੍ਰਿੰ-ਮੈਮੋਰੀ ਡਿਟਰਮਿਨਿਸਟਿਕ ਟੈਸਟ ਬੈਕਐਂਡ 'ਤੇ ਵੀ।

## ਪ੍ਰਿਧਾਨ ਮੁਲਾਂਕਣ

${ ./bench.md }

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਬਾਇਜ਼ਡ ਰੈਫਰੈਂਸ ਕਾਊਂਟਿੰਗ: 56 ਬਾਈਟ ਟਾਸਕ ਹੈਡ ਅਪਨਾਉਂਦੇ ਥ੍ਰੇਡ ਵਿੱਚ ਨਾਰਮਲ ਕਾਊਂਟ ਵਰਤਦਾ ਹੈ, ਸਿਰਫ਼ ਕ੍ਰੋਸ-ਕੋਰ ਕਲੋਨ ਕੀਤੇ ਗਏ ਵੇਕਰੇ ਹੀ ਰਿਮੋਟ ਕਾਊਂਟ ਦਾ ਰਸਤਾ ਲੈਂਦੇ ਹਨ; ਲੋਕਲ ਵੇਕਅਪ, ਕਲੋਨ ਅਤੇ ਫ੍ਰੀ ਸਭ ਨਾਰਮਲ ਰੀਡ-ਰਾਈਟ ਹਨ।
- ਪੇਜਿੰਗ ਟਾਸਕ ਸਲਾਟ: 128 ਤੋਂ 2048 ਬਾਈਟ ਤੱਕ ਦੇ ਪੰਜ size class, 16-ਬਾਈਟ alignment ਨਾਲ 16 KiB pages ਤੋਂ blocks ਕੱਟੇ ਜਾਂਦੇ ਹਨ; ਹਰ core free blocks ਦਾ cache ਰੱਖਦਾ ਹੈ, derive ਅਤੇ completion ਦੇ hot paths ਵਿੱਚ atomic instruction ਨਹੀਂ ਭੇਜੀ ਜਾਂਦੀ, ਅਤੇ address task ਦੇ ਜੀਵਨ ਕਾਲ ਦੌਰਾਨ ਬਦਲਦੇ ਨਹੀਂ; ਜਦੋਂ full page ਦੇ ਸਾਰੇ blocks ਵਾਪਸ ਹੋਣ, page ਸਿੱਧਾ global allocator ਨੂੰ ਮਿਲਾ ਦਿੱਤਾ ਜਾਂਦਾ ਹੈ; ਇੱਕ continuous 1 Hz beat ਤੋਂ ਬਾਅਦ ਅਣਵਰਤਿਆ size class ਵੀ cached blocks ਨੂੰ pages ਵਿੱਚ ਵਾਪਸ ਫਲੈਸ਼ ਕਰਦਾ ਹੈ, ਇਸ ਲਈ idle cores memory ਨੂੰ ਲੰਬੇ ਸਮੇਂ ਤੱਕ ਜਾਮ ਨਹੀਂ ਰੱਖਦੇ. alignment requirement 16 ਬਾਈਟ ਤੋਂ ਵੱਧ ਵਾਲੇ future separate heap allocation ਵਿੱਚ fallback ਕਰਦੇ ਹਨ.
- zero-atomic root wake: `block_on` root future ਦਾ waker reference count ਅਤੇ wake bit owner thread ਦੇ ordinary cell ਵਿੱਚ ਰੱਖਦਾ ਹੈ; local wake, clone ਅਤੇ drop ਕੋਈ atomic instruction ਨਹੀਂ ਭੇਜਦੇ; ਸਿਰਫ਼ ਹੋਰ thread ਵਿੱਚ clone ਕੀਤੇ wakers strong reference ਵਿੱਚ upgrade ਹੁੰਦੇ ਹਨ ਅਤੇ atomic field ਰਾਹੀਂ loop ਨੂੰ notify ਕਰਦੇ ਹਨ. cross-core wake ਇੱਕ lock-free hook slot ਰਾਹੀਂ ਭੇਜਿਆ ਜਾਂਦਾ ਹੈ, ਹੁਣ ਹਰ wake ਲਈ lock ਨਹੀਂ ਲੱਗਦੀ; shutdown signal ਉੱਤੇ ਸਭ ਤੋਂ ਪਹਿਲਾਂ in-flight cross-core signals ਦੇ ਨਿਕਲਣ ਦੀ ਉਡੀਕ ਕੀਤੀ ਜਾਂਦੀ ਹੈ, ਫਿਰ ਬਾਕੀ local references ਨੂੰ strong reference count ਵਿੱਚ convert ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਅਤੇ late wakers ਨੂੰ ਉਸ thread ਦੁਆਰਾ reclaim ਕੀਤਾ ਜਾਂਦਾ ਹੈ ਜੋ ਅੰਤਿਮ ਵਾਰ release ਕਰਦਾ ਹੈ.
- single-entry loop: executor ਹਰ round ਵਿੱਚ ਸਿਰਫ਼ ਇੱਕ context entry ਕਰਦਾ ਹੈ; wake tickets, time advance ਅਤੇ task driving same entry state ਦੁਬਾਰਾ ਵਰਤਦੇ ਹਨ; timer ਰਹਿਤ round 64-round beat ਤੇ reclaim clock ਦਾ lazy sample ਲੈਂਦਾ ਹੈ, idle ਜਾਂ pure local loop ਹੁਣ ਹਰ round ਵਿੱਚ clock ਨੂੰ call ਨਹੀਂ ਕਰਦੇ.
- remote-wake-driven adaptive spinning: ਸਿਰਫ਼ ਉਦੋਂ ਤੱਕ parking budget `SHORT_SPIN_CNT` ਤੱਕ reset ਹੁੰਦੀ ਹੈ ਜਦੋਂ ਤੱਕ tickets ਸੱਚਮੁੱਚ cross-core ਵਾਪਸ ਆਉਣ, ਜਾਂ root future remote wake ਦੇਖੇ; ਹਰ spin ਜੇ ਕੰਮ ਪ੍ਰਾਪਤ ਨਹੀਂ ਹੁੰਦਾ ਤਾਂ ਅੱਧਾ ਹੋ ਜਾਂਦੀ ਹੈ. pure single-core I/O loop ਇਸ ਲਈ kernel wait ਤੋਂ ਪਹਿਲਾਂ zero spin ਰੱਖਦਾ ਹੈ, ਅਤੇ remote producer burst ਦੌਰਾਨ ਅਗਲੀ immediate wake ਨੂੰ ਪੱਕਾ ਲਾਉਂਦਾ ਹੈ.
- tasks references ਨਹੀਂ ਰੱਖਦੇ: core context ਰਾਹੀਂ derive ਕੀਤੇ tasks ਸਿਰਫ਼ context number, inbox pointer ਅਤੇ generation ਨੋਟ ਕਰਦੇ ਹਨ, creation ਅਤੇ release ਹਰ ਇੱਕ ਵਿੱਚ ਇੱਕ reference count ਬਚਾਉਂਦੇ ਹਨ; cross-core ticket ਸਿੱਧਾ ਉਸ inbox ਵਿੱਚ ਲੰਡਿੰਗ ਕਰਦਾ ਹੈ, global registry scan ਨਹੀਂ ਕੀਤਾ ਜਾਂਦਾ. inboxes generation ਰਾਹੀਂ reuse ਹੁੰਦੇ ਹਨ, expired tickets sender ਨੂੰ ਵਾਪਸ ਜਾਂਦੇ ਹਨ, ਇਸ ਲਈ late wakers ਨਵੇਂ context ਵਿੱਚ write ਨਹੀਂ ਕਰਦੇ.
- ਜ਼ੀਰੋ-ਅਲਾਕੇਸ਼ਨ ਰੈਡੀ ਕਿਊ: 2 KB ਫਿਕਸਡ ਰਿੰਗ ਪਹਿਲੇ ਪੱਧਰ ਦੇ ਕੈਸ਼ 'ਤੇ ਰਹਿੰਦਾ ਹੈ, ਇੱਕ ਰੀਸੈਂਟ ਵੇਕਅਪ ਸਲਾਟ ਅਤੇ ਇੱਕ ਇੰਟ੍ਰੂਸਿਵ ਓਵਰਫਲੋ ਲਿੰਕਡ ਲਿਸਟ ਜੋ ਟਾਸਕ ਹੈਡ ਫੀਲਡ ਕੋਇਲੈੱਟ ਕਰਦੀ ਹੈ; ਸਪਾਈਕ ਖਤਮ ਹੋਣ 'ਤੇ ਕਿਊ ਫਿਕਸਡ ਆਕਾਰ ਵਿੱਚ ਵਾਪਸ ਆ ਜਾਂਦੀ ਹੈ।
- ਸਥਿਰ-ਸਮੇਂ ਵਾਲਾ ਟਾਈਮਰ: ਚਾਰ-ਪੱਧਰੀ 64-ਸਲਾਟ ਬਿਟਮੈਪ ਟਾਈਮ ਵ੍ਹੀਲ ਕੁੱਲ 4 KB ਥਾਂ ਲੈਂਦੀ ਹੈ; ਅਗਲੀ ਸਮਾਪਤੀ-ਸਮਾਂ ਸੀਮਾ ਬਿਟਮੈਪ ਦੇ ਘੁੰਮਾਅ ਅਤੇ ਅੰਤਲੇ ਸਿਫ਼ਰਾਂ ਦੀ ਗਿਣਤੀ ਨਾਲ ਇੱਕੋ ਵਾਰ ਕੱਢੀ ਜਾਂਦੀ ਹੈ, ਅਤੇ ਸਾਰੇ ਖਾਲੀ ਸਲਾਟ ਛੱਡ ਦਿੱਤੇ ਜਾਂਦੇ ਹਨ। ਇਸ ਤੋਂ ਇਲਾਵਾ, ਮੌਜੂਦਾ ਥਾਂ ’ਤੇ ਮੁੜ ਲੋਡ ਅਤੇ ਰੱਦ ਕੀਤੇ ਜਾ ਸਕਣ ਵਾਲਾ ਇੱਕ ਸੁਤੰਤਰ `TimerSlot` ਵੀ ਦਿੱਤਾ ਗਿਆ ਹੈ। `with_tick_ns` ਨਾਲ ਸਕੇਲ ਨੂੰ 250 µs ਜਾਂ 500 µs ’ਤੇ ਬਦਲਿਆ ਜਾ ਸਕਦਾ ਹੈ; ਚਾਰ-ਪੱਧਰੀ 64-ਸਲਾਟ ਬਣਤਰ ਅਤੇ 4 KB ਦੀ ਖਪਤ ਬਦਲੇ ਬਿਨਾਂ ਰਹਿੰਦੇ ਹਨ, ਪਰ ਪੂਰੇ ਚੱਕਰ ਦੀ ਦਰਸਾਈ ਜਾ ਸਕਣ ਵਾਲੀ ਮਿਆਦ ਸਕੇਲ ਘਟਣ ਨਾਲ ਘਟ ਜਾਂਦੀ ਹੈ। ਉਪ-ਸਕੇਲ ਸਮਾਪਤੀ-ਸਮਾਂ ਸੀਮਾ ਲਈ ਸਟੀਕ ਨੈਨੋਸਕਿੰਡ ਤੇਜ਼ ਰਾਹ ਵਰਤਿਆ ਜਾਂਦਾ ਹੈ; ਸਮਾਂ ਪੂਰਾ ਨਾ ਹੋਣ ਤੱਕ ਲਿੰਕਡ ਲਿਸਟ ਨੂੰ ਨਹੀਂ ਛੇੜਿਆ ਜਾਂਦਾ, ਅਤੇ ਪੱਧਰਾਂ ਵਿਚਕਾਰ ਕੈਸਕੇਡ ਹੋਣ ’ਤੇ ਸਮਾਪਤ ਹੋ ਚੁੱਕੀ ਪੂਰੀ ਲਿੰਕਡ ਲਿਸਟ ਨੂੰ ਇੱਕੋ ਵਾਰ ਬੈਚ ਵਿੱਚ ਮੁੜ ਵੰਡਿਆ ਜਾਂਦਾ ਹੈ, ਜਦਕਿ ਇੱਕੋ ਸਲਾਟ ਅੰਦਰ FIFO ਕ੍ਰਮ ਕਾਇਮ ਰਹਿੰਦਾ ਹੈ। ਬੈਚ ਰੱਦੀਕਰਨ ਕੇਵਲ ਮੌਜੂਦਾ ਨਿਊਨਤਮ ਮੁੱਲ ਨੂੰ ਹਟਾਉਣ ਤੋਂ ਬਾਅਦ ਇੱਕ ਵਾਰ ਮੁੜ-ਗਣਨਾ ਕਰਦਾ ਹੈ, ਤਾਂ ਜੋ ਹਰੇਕ ਨੂੰ ਵੱਖਰੇ ਤੌਰ ’ਤੇ ਮੁੜ ਸਕੈਨ ਨਾ ਕਰਨਾ ਪਵੇ।
- ਇਨਰਸ਼ੀਆਲ ਵਾਲ-ਕਲਾਕ ਅਤੇ ਜਾਗਣ ਤੋਂ ਬਾਅਦ ਦਾ ਹੁੱਕ: `now_ns` / `now_ms` ਹਰ ਚੱਕਰ ਵਿੱਚ ਐਗਜ਼ੀਕਿਊਟਰ ਵੱਲੋਂ ਕੈਸ਼ ਕੀਤੇ ਮੋਨੋਟੋਨਿਕ ਕਲਾਕ ਨੂੰ ਪੜ੍ਹਦੇ ਹਨ; `wall_clock_us` / `wall_clock_ms` ਇਨਰਸ਼ੀਆਲ ਕੈਲੀਬ੍ਰੇਸ਼ਨ ਰਾਹੀਂ `clock_gettime` ਸਿਸਟਮ ਕਾਲਾਂ ਦੀ ਉੱਚ-ਆਵਿਰਤੀ ਵਰਤੋਂ ਤੋਂ ਬਚਦੇ ਹਨ। `register_wake_hook` ਕਨੈਕਸ਼ਨ ਪੂਲ ਜਾਂ ਸਟੇਟ ਮਸ਼ੀਨਾਂ ਨੂੰ ਜਨਰੇਸ਼ਨ ਅਨੁਸਾਰ ਕਰਨਲ ਵੱਲੋਂ ਜਾਗਣ ਤੋਂ ਵਾਪਸੀ ਬਾਅਦ ਚੱਲਣ ਵਾਲੇ ਘੱਟ-ਓਵਰਹੈੱਡ ਕਾਲਬੈਕ ਰਜਿਸਟਰ ਕਰਨ ਦੀ ਆਗਿਆ ਦਿੰਦਾ ਹੈ।
- ਭਾਰਿਤ ਸਮੂਹ ਸ਼ੈਡਿਊਲਿੰਗ: ਸਹਾਇਕ ਸ਼ੈਡਿਊਲਿੰਗ ਸਮੂਹ ਸਭ ਤੋਂ ਘੱਟ ਸਕੇਲ ਕੀਤੇ ਵਰਚੁਅਲ ਰਨਟਾਈਮ ਦੇ ਆਧਾਰ ’ਤੇ ਚੋਣ ਕਰਦੇ ਹਨ; ਹਿੱਸੇ ਦੀ ਰੂਪਾਂਤਰਣ ਲਈ ਪਹਿਲਾਂ ਤੋਂ ਗਿਣੇ ਫਿਕਸਡ-ਪੁਆਇੰਟ ਪ੍ਰਤਿਲੋਮ ਵਰਤੇ ਜਾਂਦੇ ਹਨ, ਜਿਸ ਨਾਲ ਇੱਕ ਗੁਣਾ-ਜੋੜ ਅਤੇ ਇੱਕ ਸੱਜਾ ਸ਼ਿਫ਼ਟ ਕਰਕੇ ਹੀ ਬਿਲਿੰਗ ਹੋ ਜਾਂਦੀ ਹੈ ਅਤੇ ਹੁਣ ਪੂਰਨ-ਅੰਕ ਭਾਗ ਨਹੀਂ ਦੇਣਾ ਪੈਂਦਾ। ਹਰ ਪੋਲ ਵਿੱਚ ਵਾਲ-ਕਲਾਕ ਦੇ ਅੰਤਰ ਅਨੁਸਾਰ ਬਿਲਿੰਗ ਕੀਤੀ ਜਾਂਦੀ ਹੈ; ਇੱਕੋ ਬਿਲਿੰਗ ਦੀ ਉੱਪਰੀ ਹੱਦ ਕੋਆਪਰੇਟਿਵ ਸਲਾਈਸ ਹੈ, ਅਤੇ ਕੋਰ-ਥ੍ਰੈੱਡ ਨੂੰ ਓਪਰੇਟਿੰਗ ਸਿਸਟਮ ਵੱਲੋਂ ਪ੍ਰੀਐਮਪਟ ਕੀਤਾ ਗਿਆ ਸਮਾਂ ਪ੍ਰੀਐਮਪਟ ਕੀਤੇ ਸਮੂਹ ਵਿੱਚ ਨਹੀਂ ਗਿਣਿਆ ਜਾਂਦਾ। `poll` ਅੰਦਰ ਅਸਲ ਬਲਾਕਿੰਗ ਲਈ ਵੀ ਕੇਵਲ ਇੱਕ ਸਲਾਈਸ ਹੀ ਗਿਣਿਆ ਜਾਂਦਾ ਹੈ, ਕਿਉਂਕਿ ਉਹ ਪੂਰੇ ਕੋਰ ’ਤੇ ਇਕੱਲਾ ਕਬਜ਼ਾ ਕਰ ਚੁੱਕਾ ਹੁੰਦਾ ਹੈ ਅਤੇ ਬਲਾਕਿੰਗ ਟਾਸਕ ਮੂਲ ਰੂਪ ਵਿੱਚ ਬਲਾਕਿੰਗ ਪੂਲ ਨੂੰ ਸੌਂਪਿਆ ਜਾਣਾ ਚਾਹੀਦਾ ਹੈ। ਜਿਨ੍ਹਾਂ ਕੋਰਾਂ ਨੇ ਕਦੇ ਵੀ ਸਹਾਇਕ ਸਮੂਹ ਨਹੀਂ ਵਰਤੇ, ਉਹ ਆਈਡਲ ਰੀਸੈੱਟ ਨੂੰ ਪੂਰੀ ਤਰ੍ਹਾਂ ਛੱਡ ਦਿੰਦੇ ਹਨ।
- idle memory reclaim: 1 Hz reclaim hook loop ਨਾਲ advance ਹੁੰਦਾ ਹੈ; slot table, buffer pool ਜਾਂ driver ਇਸਦੇ ਜ਼ਰੀਏ idle physical memory ਵਾਪਸ ਕਰ ਸਕਦੇ ਹਨ, ਕੋਈ dedicated timer task ਨਹੀਂ ਚਾਹੀਦਾ; hooks generation ਵਾਲੀ dense slot table ਵਿੱਚ ਰੱਖੇ ਜਾਂਦੇ ਹਨ, unregister ਅਤੇ liveness check ਦੋਵੇਂ constant time ਹਨ, beat snapshot same buffer ਦੁਬਾਰਾ ਵਰਤਦਾ ਹੈ, stable runtime ਵਿੱਚ allocation ਨਹੀਂ ਹੁੰਦੀ; task slot table ਦੀ idle size class ਵੀ ਇਸ beat ਤੇ attach ਕੀਤੀ ਜਾਂਦੀ ਹੈ, ਅਤੇ ਸਿਰਫ਼ cached blocks ਹੋਣ ਉੱਤੇ ਅਗਲੇ reclaim time ਨੂੰ parking upper bound ਵਿੱਚ include ਕੀਤਾ ਜਾਂਦਾ ਹੈ.
- lazy-start blocking pool: ਸਭ ਤੋਂ ਪਹਿਲਾ blocking task worker thread create ਕਰਦਾ ਹੈ, idle timeout ਬਾਅਦ thread ਆਪੇ ਨਿਕਲ ਜਾਂਦਾ ਹੈ, ਜੋ cores blocking capability ਨਹੀਂ ਵਰਤਦੇ, ਉਹਨਾਂ ਵਿੱਚ ਕੋਈ residual thread ਨਹੀਂ ਰਹਿੰਦੀ; results lock-free single-value channel ਰਾਹੀਂ ਵਾਪਸ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, waiting side poll ਕਰਦੇ ਹੋਏ lock ਨਹੀਂ ਲਾਉਂਦਾ, cancellation ਅਤੇ pool closure ਦੋਵੇਂ clear error ਵਿੱਚ resolve ਹੁੰਦੇ ਹਨ.
- ਕ੍ਰਮਵਾਰ ਸ਼ੱਟਡਾਊਨ: ਈਜ਼ੈਕਿਊਟਰ ਪਹਿਲਾਂ ਰੂਟ ਵੇਕਅਪ ਬੰਦ ਕਰਦਾ ਹੈ, ਫਿਰ ਐਕਟਿਵ ਟਾਸਕ ਕੈਂਸਲ ਕਰਦਾ ਹੈ, ਟਾਈਮਰ ਵਹੀਲ ਖਾਲੀ ਕਰਦਾ ਹੈ, ਵਰਕਰ ਥ੍ਰੇਡ ਜੋੜਦਾ ਹੈ, ਅਤੇ ਅੰਤ ਵਿੱਚ ਡ੍ਰਾਈਵਰ ਛੱਡਦਾ ਹੈ; ਬਾਅਦ ਵਾਲੇ ਵੇਕਅਪ ਸਿਰਫ਼ ਬੰਦ ਸਿਗਨਲ 'ਤੇ ਹੀਟ ਕਰਦੇ ਹਨ।
- `no_std` + `alloc` dual track: default `std` feature system clock, blocking thread pool ਅਤੇ standard library error conversion ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ; default feature band ਸਿੱਟਣ ਬਾਅਦ, scheduling kernel, time wheel ਅਤੇ ticket inbox ਪੂਰੀ tarah compile ਹੁੰਦੇ ਹਨ, local state ਇੱਕ unified slot interface ਦੁਆਰਾ carry ਕੀਤਾ ਜਾਂਦਾ ਹੈ, bare-metal platforms `register_bare_tls_hook` ਵਰਤ ਕੇ “current core id + per-core slot pointer” callback register ਕਰ ਸਕਦੇ ਹਨ, register ਨਾ ਹੋਣ ਉੱਤੇ core 0 ਦੀ built-in static slot ਵਿੱਚ fallback ਹੁੰਦਾ ਹੈ.

## ਫਾਈਲ ਵਿਵਸਥਾ

- `src/lib.rs`: ਪੈਕੇਜ-ਪੱਧਰੀ ਸੰਖੇਪ ਅਤੇ ਜਨਤਕ ਇੰਟਰਫੇਸ ਦਾ ਨਿਰਯਾਤ।
- `src/task/`: ਟਾਸਕ ਹੈਡਰ, ਆਫਸੈੱਟ ਰੈਫਰੈਂਸ ਕਾਊਂਟਿੰਗ, ਸਟੇਟ ਮਸ਼ੀਨ ਅਤੇ ਕੱਚੇ ਟਾਸਕ ਹੈਂਡਲ।
- `src/slab.rs`: ਹਰ ਕੋਰ ਲਈ ਆਕਾਰ-ਵਰਗੀ ਟਾਸਕ-ਸਲਾਟ ਕੈਸ਼, 16 KiB ਪੇਜ-ਬਲਾਕ ਅਤੇ ਪੇਜ-ਪੱਧਰੀ ਰੀਸਾਈਕਲਿੰਗ।
- `src/tls.rs`: ਕੋਰ-ਲੋਕਲ ਸਟੇਟ ਲਈ ਇਕਸਾਰ ਸਲਾਟ, ਹੋਸਟ-ਥ੍ਰੈੱਡ ਲੋਕਲ ਡਾਟਾ ਅਤੇ ਨੇਟਿਵ-ਕੋਡ ਸਲਾਟ ਕਾਲਬੈਕ।
- `src/cold_mutex.rs`: ਕੋਲਡ-ਪਾਥ ਮਿਊਚੁਅਲ ਐਕਸਕਲੂਜ਼ਨ: ਹੋਸਟ `Mutex` ਜਾਂ ਨੇਟਿਵ-ਕੋਡ ਸਿੰਗਲ-ਬਾਈਟ ਸਪਿਨਲਾਕ।
- `src/portable.rs`: ਪੈਨਿਕ ਕਨਵਰਜੈਂਸ, ਰੈਫਰੈਂਸ-ਕਾਊਂਟ ਓਵਰਫਲੋ ’ਤੇ ਸਮਾਪਤੀ ਅਤੇ ਯੀਲਡ-ਬੈਕ।
- `src/waker.rs`: ਦੋ-ਰਾਹੀ ਵੇਕਰ ਟੇਬਲ, ਬੋਰੋ-ਵੇਕਰ ਅਤੇ ਕਰਾਸ-ਕੋਰ ਟਿਕਟ ਇਨਬਾਕਸ।
- `src/queue/`: ਰੈਡੀ ਰਿੰਗ, ਓਵਰਫਲੋ ਲਿੰਕਡ ਲਿਸਟ, ਕੋਆਪਰੇਟਿਵ ਬਜਟ ਅਤੇ ਕੋਰ ਕੰਟੈਕਸਟ।
- `src/timer/`: ਟਾਈਮ ਵ੍ਹੀਲ, ਸਲੀਪ ਅਤੇ ਟਾਈਮਆਊਟ ਪ੍ਰਿਮਿਟਿਵ, ਚੱਕਰੀ ਟਾਈਮਰ ਅਤੇ ਰੀਸਾਈਕਲਿੰਗ ਹੁੱਕ।
- `src/blocking.rs`: ਲੋੜ ਅਨੁਸਾਰ ਬਣਨ ਵਾਲਾ ਅਤੇ ਆਈਡਲ ਹੋਣ ’ਤੇ ਬੰਦ ਹੋਣ ਵਾਲਾ ਬਲਾਕਿੰਗ ਥ੍ਰੈੱਡ ਪੂਲ (ਕੇਵਲ `std` ਅਧੀਨ)।
- `src/exec/`: ਐਗਜ਼ੀਕਿਊਟਰ ਲੂਪ, ਸਿਸਟਮ ਕਲਾਕ ਅਤੇ ਬੰਦ ਹੋਣ ਦਾ ਕ੍ਰਮ।
- `src/join.rs`: ਟਾਸਕ ਜੌਇਨ ਹੈਂਡਲ ਅਤੇ ਨਤੀਜਾ ਐਕਸਟੈਂਸ਼ਨ।
- `src/comb.rs`: ਜ਼ੀਰੋ-ਐਲੋਕੇਸ਼ਨ `join`, `try_join`, `select` ਅਤੇ `Either`।
- `src/error.rs`: ਟਾਸਕ ਅਸਫਲਤਾ ਦੇ ਕਾਰਨ।
- `examples/exec_loop.rs`: ਪੂਰਾ ਪ੍ਰਦਰਸ਼ਨ: ਟਾਸਕ ਪੈਦਾ ਕਰਨਾ, ਯੀਲਡਿੰਗ, ਟਾਈਮਿੰਗ, ਬਲਾਕਿੰਗ ਅਤੇ ਬੰਦ ਹੋਣ ਵੇਲੇ ਸਫ਼ਾਈ।

## ਵਰਤੋਂ ਅਤੇ ਇੰਟਰਫੇਸ

```rust
//! ਇੱਕ deterministic mock backend ਉੱਤੇ ਇੱਕ `Executor` ਚਲਾਉਣਾ: tasks derive ਕਰਨਾ,
//! cooperative yield, sleep, interval ਅਤੇ timeout ਦੀ ਉਡੀਕ ਕਰਨੀ, ਇੱਕ
//! blocking closure, 1 Hz reclaim hook mount ਕਰਨਾ, ਅਤੇ executor ਦੇ drop ਹੋਣ ਦੌਰਾਨ
//! background tasks cancel ਹੁੰਦੇ ਹਨ.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// received reclaim ticks ਦੀ ਗਿਣਤੀ count ਕਰਨੀ.
struct TickHook {
  /// received ticks ਦੀ ਗਿਣਤੀ.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// ਉਸ future ਦੁਆਰਾ owned flag, future drop ਹੋਣ ਉੱਤੇ set ਹੁੰਦਾ ਹੈ.
struct DropProbe {
  /// main thread ਨਾਲ shared flag.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// demo ਲਈ collected value.
struct Summary {
  /// derived task ਦਾ output, `JoinResultExt` ਰਾਹੀਂ ਪੜ੍ਹਿਆ ਜਾਂਦਾ ਹੈ.
  joined: u32,
  /// free entry ਰਾਹੀਂ derive ਕੀਤੇ task ਦਾ output.
  nested: u32,
  /// offloaded blocking closure ਦਾ output.
  offloaded: u32,
  /// root future sleep ਦੌਰਾਨ received reclaim ticks ਦੀ ਗਿਣਤੀ.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // derived task value ਪੈਦਾ ਕਰਨ ਤੋਂ ਪਹਿਲਾਂ ਤਿੰਨ ਵਾਰ yield ਕਰਦਾ ਹੈ.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // free entry current thread ਦੇ entered context ਨੂੰ point ਕਰਦਾ ਹੈ.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // blocking closure core ਬਾਹਰ execute ਹੁੰਦਾ ਹੈ, ਅਤੇ loop ਰਾਹੀਂ result report ਕਰਦਾ ਹੈ.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // ਹਰ period ਵਿੱਚ ਇੱਕ tick, same 4 KB time wheel ਦੁਆਰਾ provide ਕੀਤਾ ਜਾਂਦਾ ਹੈ.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // inner sleep deadline ਤੋਂ ਪਾਰ ਜਾਂਦਾ ਹੈ, ਇਸ ਲਈ race ਪਹਿਲਾਂ timeout ਹੁੰਦਾ ਹੈ.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // cancel ਕੀਤਾ task return value ਦੀ ਥਾਂ cancellation report ਕਰਦਾ ਹੈ.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // simulated clock ਇੱਕ interval ਪਾਰ ਕਰਨ ਬਾਅਦ, 1 Hz hook fire ਹੁੰਦਾ ਹੈ.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // background task ਇੱਥੇ park ਹੁੰਦਾ ਹੈ; executor drop ਹੋਣ ਉੱਤੇ ਉਹ cancel ਹੁੰਦਾ ਹੈ.
    // probe future ਦੁਆਰਾ captured ਹੁੰਦਾ ਹੈ, ਇਸ ਲਈ poll ਨਾ ਹੋਏ task ਵੀ ਉਸਨੂੰ drop ਕਰਦਾ ਹੈ.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

ਪੂਰਾ ਡੈਮੋ `examples/exec_loop.rs` ਵਿੱਚ ਹੈ, ਡਿਟਰਮਿਨਿਸਟਿਕ ਟੈਸਟ ਬੈਕਐਂਡ 'ਤੇ ਚਲਾਇਆ ਜਾਂਦਾ ਹੈ।

## ਇੰਟਰਫੇਸ

### ਈਜ਼ੈਕਿਊਟਰ

`Executor<D, C = SystemClock>` `ExecutorWithClock<D, C>` ਦਾ `std` ਵਿੱਚ alias ਹੈ, ਇਹ ਇੱਕ core context ਅਤੇ ਇੱਕ driver ਨੂੰ attach ਕਰਦਾ ਹੈ; bare-metal ਵਿੱਚ system clock ਨਹੀਂ ਹੁੰਦਾ, ਇਸ ਲਈ `Executor<D, C>` clock type ਨੂੰ explicitly ਦੇਣਾ ਪੈਂਦਾ ਹੈ. ਇੱਕ generic struct ਦੋਵੇਂ builds carry ਕਰਦੀ ਹੈ, loop ਅਤੇ shutdown order ਸਿਰਫ਼ ਇੱਕ ਵਾਰ ਲਿਖੇ ਜਾਂਦੇ ਹਨ.

- `new`, `with_driver_clock`, `with_clock`: ਕ੍ਰਮਵਾਰ system clock, driver ਦਾ own clock ਜਾਂ arbitrary clock ਨਾਲ construct ਕਰਦੇ ਹਨ; `new` ਸਿਰਫ਼ `std` ਵਿੱਚ available ਹੈ.
- `driver`, `ctx`, `local_wake`, `enter`: ਡ੍ਰਾਈਵਰ, ਕੋਰ ਕੰਟੈਕਸਟ, ਲੂਪ ਵੇਕ ਹੈਂਡਲ ਵਾਪਸ ਲਿਆਉਣਾ ਜਾਂ ਕੰਟੈਕਸਟ ਵਿੱਚ ਆਉਣਾ।
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: ਉਹ task derive ਕਰਦੇ ਹਨ, blocking closure submit ਕਰਦੇ ਹਨ, pool create ਹੋਣ ਤੋਂ ਪਹਿਲਾਂ configuration set ਕਰਦੇ ਹਨ; ਪਿਛਲੇ ਦੋ `std` ਵਿੱਚ ਹੀ ਮੌਜੂਦ ਹਨ.
- `set_poll_budget`, `poll_budget`: poll budget install ਜਾਂ read ਕਰਦੇ ਹਨ; `PollBudget` cooperative task budget ਅਤੇ userspace busy-poll budget ਵਿੱਚ divide ਹੁੰਦਾ ਹੈ, `from_mode` `PollMode::BusyPoll` ਨੂੰ 50 µs ਤੋਂ ਵੱਧ ਨਹੀਂ ਹੋਣ ਵਾਲੇ spin window ਨੂੰ map ਕਰਦਾ ਹੈ, ਹੋਰ wait strategies interrupt budget maintain ਕਰਦੇ ਹਨ.
- `register_reclaim`, `unregister_reclaim`: 1 Hz ਰੀਕਲੇਮ ਹੁੱਕ ਜੋੜਨਾ/ਹਟਾਉਣਾ।
- `block_on`: root future drive ਕਰਦਾ ਹੈ. ਹਰ round ਵਿੱਚ ਪਹਿਲਾਂ cross-core tickets clear ਕੀਤੇ ਜਾਂਦੇ ਹਨ, time wheel ਅਤੇ reclaim beat advance ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਅਤੇ ਇੱਕ cooperative budget ਦਾ round execute ਕੀਤਾ ਜਾਂਦਾ ਹੈ; single-core fast path ਉਦੋਂ direct ਅਗਲੇ round ਵਿੱਚ ਜਾਂਦਾ ਹੈ ਜਦੋਂ local queue, pending ticket ਜਾਂ root wake ਵਿੱਚ ਕੰਮ ਬਾਕੀ ਹੋਵੇ, ਸਿਰਫ਼ ਤਿੰਨੇ ਖਾਲੀ ਹੋਣ ਉੱਤੇ wait ਕੀਤਾ ਜਾਂਦਾ ਹੈ. timer ਨਾ ਹੋਣ ਅਤੇ driver `has_dirty_reclaim()` false ਹੋਣ ਉੱਤੇ `None` pass ਕਰਕੇ infinite block ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਨਹੀਂ ਤਾਂ nearest deadline ਅਨੁਸਾਰ bounded wait ਕੀਤਾ ਜਾਂਦਾ ਹੈ. local empty queue check ਸਿਰਫ਼ length count ਪੜ੍ਹਦਾ ਹੈ, ready ring scan ਨਹੀਂ ਕਰਦਾ. time wheel ਵਿੱਚ deadline ਨਾ ਹੋਣ, reclaim hook ਨਾ ਹੋਣ, ਅਤੇ driver clean ਹੋਣ ਵਾਲੇ round ਵਿੱਚ clock read skip ਕੀਤਾ ਜਾਂਦਾ ਹੈ, reading ਪਿਛਲੇ advance position ਤੇ ਰਹਿੰਦਾ ਹੈ; ਇਸ ਤੋਂ ਬਾਅਦ mount ਕੀਤੇ relative deadlines ਅਤੇ periodic beats ਪਹਿਲਾਂ clock ਨਾਲ ਉਹ reading refresh ਕਰਦੇ ਹਨ, ਫਿਰ absolute time ਵਿੱਚ resolve ਹੁੰਦੇ ਹਨ. ਆਪਣੇ future ਦੇ ਅੰਦਰ reenter ਹੋਣ ਉੱਤੇ direct error report ਹੁੰਦਾ ਹੈ.
- `Clock` ਅਤੇ `LocalSpawn` ਅਦਾ ਕਰਦਾ ਹੈ; ਡਿਸਟ੍ਰਕਸ਼ਰ ਫਿਕਸਡ ਕ੍ਰਮ 'ਤੇ ਸਿਗਨਲ ਬੰਦ ਕਰਦਾ ਹੈ, ਟਾਸਕ ਕੈਂਸਲ ਕਰਦਾ ਹੈ, ਵਰਕਰ ਥ੍ਰੇਡ ਜੋੜਦਾ ਹੈ ਅਤੇ ਡ੍ਰਾਈਵਰ ਛੱਡਦਾ ਹੈ।

`SystemClock` `Instant` ਨੂੰ origin ਵਜੋਂ ਵਰਤਦਾ ਹੈ, readings monotonic nanoseconds ਹਨ, system sleep time exclude ਕੀਤੀ ਜਾਂਦੀ ਹੈ, ਅਤੇ ਇਹ ਸਿਰਫ਼ `std` ਵਿੱਚ available ਹੈ. bare-metal ਉੱਤੇ caller `with_clock` ਰਾਹੀਂ ਆਪਣਾ `Clock` pass ਕਰਦਾ ਹੈ.

### ਕੋਰ ਕੰਟੈਕਸਟ ਅਤੇ ਟਾਸਕ

`CoreContext` ਰੈਡੀ ਕਿਊ, ਐਕਟਿਵ ਟਾਸਕ ਟੇਬਲ, ਟਾਈਮਰ ਵਹੀਲ, ਕ੍ਰੋਸ-ਕੋਰ ਟਿਕਟ ਇਨਬਾਕਸ ਅਤੇ ਬਲਾਕਿੰਗ ਪੂਲ ਰੱਖਦਾ ਹੈ।

- `new`, `with_now_ns`: ਜ਼ੀਰੋ ਤੋਂ ਜਾਂ ਦਿੱਤੇ ਪੜ੍ਹਾਅ ਨਾਲ ਬਣਾਉਣਾ।
- `enter`: ਗਾਰਡ ਡਿਸਟ੍ਰਕਟ ਹੋਣ ਤੱਕ ਕੰਟੈਕਸਟ ਵਿੱਚ ਆਉਣਾ; `spawn` ਟਾਸਕ ਡੈਰਾਈਵ ਕਰਦਾ ਹੈ।
- `drive_budget`, `drive_until_idle`, `drain_remote`: ਇੱਕ ਕੋ-ਓਪਰੇਟਿਵ ਬਜਟ ਚਲਾਉਣਾ, ਆਈਡਲ ਤੱਕ ਚਲਾਉਣਾ, ਜਾਂ ਸਿਰਫ਼ ਰਿਮੋਟ ਟਿਕਟ ਪ੍ਰੋਸੈਸ ਕਰਨਾ।
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: timeline advance ਅਤੇ query ਕਰਦੇ ਹਨ; `next_deadline_ns` ਉਹ cache read ਕਰਦਾ ਹੈ ਜੋ ਹਰ mount, unmount ਅਤੇ advance ਤੇ refresh ਹੁੰਦੀ ਹੈ, query ਆਪ time wheel borrow ਨਹੀਂ ਕਰਦੀ.
- `next_slab_reclaim_ns`: task slot idle reclaim ਦਾ ਅਗਲਾ 1 Hz beat, ਸਿਰਫ਼ cached blocks ਹੋਣ ਉੱਤੇ return ਕੀਤਾ ਜਾਂਦਾ ਹੈ.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` ਕੇਵਲ `std` ਅਧੀਨ ਮੌਜੂਦ ਹਨ।

ਰੈਡੀ ਕਤਾਰ `CoreContext::drive_budget` ਅਤੇ `has_queued` ਦੁਆਰਾ ਸੰਚਾਲਿਤ ਹੁੰਦੀ ਹੈ; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` ਅਤੇ `clear` ਕ੍ਰੇਟ ਦੇ ਅੰਦਰੂਨੀ ਲੇਆਉਟ ਵੇਰਵੇ ਹਨ। `drive_budget` ਇੱਕ `DriveStat { polled, has_more }` ਵਾਪਸ ਕਰਦਾ ਹੈ। `COOP_BUDGET` ਜਨਤਕ ਕੋਆਪਰੇਟਿਵ ਬਜਟ ਹੈ; ਰਿੰਗ ਦੀ ਸਮਰੱਥਾ, LIFO ਲਗਾਤਾਰ-ਖਿੱਚ ਦੀ ਉੱਪਰੀ ਹੱਦ ਅਤੇ ਸਥਿਰ ਆਕਾਰ ਸਾਰੇ ਕ੍ਰੇਟ-ਅੰਦਰੂਨੀ ਲੇਆਉਟ ਸਥਿਰਾਂਕ ਹਨ ਅਤੇ ਬਾਹਰੀ ਕੋਡ ਵੱਲੋਂ ਨਾਮਿਤ ਨਹੀਂ ਕੀਤੇ ਜਾਂਦੇ।

`spawn_local` ਅਤੇ `try_spawn_local` current entered context ਵਿੱਚ tasks derive ਕਰਦੇ ਹਨ, `yield_now` ਇੱਕ ਵਾਰ yield ਕਰਦਾ ਹੈ ਅਤੇ rescheduling ਨੂੰ FIFO side ਲਈ hand over ਕਰਦਾ ਹੈ. `RawTask` task-level scheduling, cancellation, wake ਅਤੇ join provide ਕਰਦਾ ਹੈ; `TaskSched` task ਦੁਆਰਾ carry ਕੀਤਾ scheduler contract ਹੈ, `TaskHdr` fixed 56-byte task header ਹੈ, ਅਤੇ `current_owner_id` current thread ਦਾ owner id return ਕਰਦਾ ਹੈ.

`JoinHandle<T>` ਦੀ ਉਡੀਕ ਕਰਦਾ join task completion notification ਰਾਹੀਂ FIFO side ਉੱਤੇ enqueue ਕੀਤਾ ਜਾਂਦਾ ਹੈ, most-recent wake slot ਦੀ ਥਾਂ; ਜੋ same-level tasks ਆਖ਼ਿਰੀ finish ਹੁੰਦੇ ਹਨ ਉਹ ਆਮ ਤੌਰ 'ਤੇ same round ਵਿੱਚ end ਹੁੰਦੇ ਹਨ, join side ਨੂੰ ਪਹਿਲਾਂ run ਕਰਨਾ ਸਿਰਫ਼ ਉਸਨੂੰ ਵਾਰੀ block ਕਰ ਦੇਵੇਗਾ. `JoinHandle<T>` `Future<Output = ExecResult<T>>` implement ਕਰਦਾ ਹੈ, `std` ਵਿੱਚ ਉਹ alias `io::Result<T>` ਹੈ, bare-metal ਉੱਤੇ allocation-independent `hio_trait::IoResult<T>` ਹੈ; `is_finished`, `cancel`, `detach` ਅਤੇ `abort` provide ਹੁੰਦੇ ਹਨ. `JoinResultExt` result ਉੱਤੇ `exec_error`, `is_cancelled`, `is_panicked` ਅਤੇ `unwrap_or_cancel` provide ਕਰਦਾ ਹੈ, ਜਿਸ ਨਾਲ cancellation ਅਤੇ panic ਨੂੰ ਵੱਖ-ਵੱਖ ਤਰੀਕੇ ਨਾਲ handle ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ.

### ਟਾਈਮਿੰਗ

`TimerWheel` ਇੱਕ ਚਾਰ-ਪੱਧਰੀ ਬਿਟਮੈਪ ਟਾਈਮ ਵ੍ਹੀਲ ਹੈ; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` ਅਤੇ `next_deadline_ns` ਮਾਊਂਟਿੰਗ, ਰੱਦੀਕਰਨ, ਅੱਗੇ ਵਧਾਉਣ ਅਤੇ ਪੁੱਛਗਿੱਛ ਨੂੰ ਕਵਰ ਕਰਦੇ ਹਨ। `SLOT_CNT` ਅਤੇ `WHEEL_SPAN` ਕ੍ਰੇਟ-ਅੰਦਰੂਨੀ ਲੇਆਉਟ ਸਥਿਰਾਂਕ ਹਨ; `NS_PER_TICK` ਜਨਤਕ ਡਿਫਾਲਟ ਸਕੇਲ ਹੈ, ਜਦਕਿ `NS_PER_TICK_NZ` ਸਕੇਲ ਕੰਸਟ੍ਰਕਟਰਾਂ ਲਈ ਇਸਦਾ `NonZeroU64` ਰੂਪ ਹੈ। `tick_ns` ਅਤੇ `span_ns` ਕ੍ਰਮਵਾਰ ਚੱਲ ਰਹੇ ਸਕੇਲ ਅਤੇ ਦਰਸਾਈ ਜਾ ਸਕਣ ਵਾਲੀ ਸਭ ਤੋਂ ਲੰਮੀ ਮਿਆਦ ਦੱਸਦੇ ਹਨ। `WHEEL_SPAN` ਹਮੇਸ਼ਾ ਸਕੇਲ ਇਕਾਈਆਂ ਵਿੱਚ ਗਿਣਿਆ ਜਾਂਦਾ ਹੈ (2²⁴ ਟਿੱਕ), ਇਸ ਲਈ `span_ns = WHEEL_SPAN × tick_ns`: ਡਿਫਾਲਟ 1 ms ਲਗਭਗ 4.7 ਘੰਟੇ, 250 µs ਲਗਭਗ 70 ਮਿੰਟ ਅਤੇ 125 µs ਲਗਭਗ 35 ਮਿੰਟ ਹਨ।

`sleep` ਅਤੇ `sleep_until` embedded `TimerNode` ਵਾਲੇ `Sleep` return ਕਰਦੇ ਹਨ, memory allocation ਨਹੀਂ ਹੁੰਦੀ; node first poll ਉੱਤੇ in-place initialize ਹੁੰਦਾ ਹੈ, ਇਸ ਲਈ inner future ready ਹੋਣ ਅਤੇ never polled `Timeout` ਸਿਰਫ਼ deadline description ਲਿਖਦਾ ਹੈ, node build ਨਹੀਂ ਕਰਦਾ, `node` ਉਸਦੀ first poll ਤੋਂ ਪਹਿਲਾਂ `None` return ਕਰਦਾ ਹੈ. `timeout` ਅਤੇ `timeout_at` `Timeout<F>` return ਕਰਦੇ ਹਨ, timeout `Elapsed` report ਕਰਦਾ ਹੈ; `interval` `Interval` return ਕਰਦਾ ਹੈ, `tick` period ਅਨੁਸਾਰ advance ਹੁੰਦਾ ਹੈ ਅਤੇ accumulated ticks skip ਕਰਦਾ ਹੈ. `Deadline` `Instant` (`std` only) ਜਾਂ nanosecond reading accept ਕਰਦਾ ਹੈ.

`register_reclaim`, `try_register_reclaim` ਅਤੇ `unregister_reclaim` ਕੰਟੈਕਸਟ ਵਿੱਚ ਦਾਖ਼ਲ ਹੋਣ ਵਾਲੇ 1 Hz ਰੀਸਾਈਕਲਿੰਗ ਹੁੱਕਾਂ ਦਾ ਪ੍ਰਬੰਧਨ ਕਰਦੇ ਹਨ, ਜਿਨ੍ਹਾਂ ਦਾ ਚੱਕਰ `RECLAIM_INTERVAL_NS` ਹੈ; `TimerStat { fired, reclaimed }` ਇੱਕ ਅੱਗੇ-ਵਧਾਉਣ ਦੌਰਾਨ ਟ੍ਰਿਗਰ ਹੋਏ ਨੋਡਾਂ ਅਤੇ ਨਿਭਾਏ ਗਏ ਹੁੱਕਾਂ ਦੀ ਗਿਣਤੀ ਦੱਸਦਾ ਹੈ। ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਉਸੇ ਕੰਟੈਕਸਟ ਵਿੱਚ ਹੁੰਦੀ ਹੈ ਜਿਸ ਵਿੱਚ ਕਾਲ ਹੋਈ ਹੈ, ਜਾਂ `Executor`/`CoreContext` ਵੱਲੋਂ ਨਾਮਿਤ ਕੰਟੈਕਸਟ ਵਿੱਚ; ਵਾਪਸ ਕੀਤਾ `ReclaimId` ਮਾਲਕ ਕੰਟੈਕਸਟ ਅਤੇ ਜਨਰੇਸ਼ਨ-ਸਹਿਤ ਸਲਾਟ ਕੀ ਨੂੰ ਰਿਕਾਰਡ ਕਰਦਾ ਹੈ ਅਤੇ `!Send` ਹੈ: ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਰੱਦ ਕਰਨ ਵੇਲੇ ਕੇਵਲ ਮਾਲਕ ਦੀ ਜਾਂਚ ਕੀਤੀ ਜਾਂਦੀ ਹੈ, ਭਾਵੇਂ ਇਸ ਵੇਲੇ ਕਿਹੜਾ ਕੰਟੈਕਸਟ ਦਾਖ਼ਲ ਹੋਇਆ ਹੋਵੇ; ਮਾਲਕ ਨਸ਼ਟ ਹੋਣ ’ਤੇ `false` ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।

`WeakReclaim<T>` `Rc<T>` ਨੂੰ ਵੈਕ ਰਿਫਰੈਂਸ ਤੱਕ ਘਟਾ ਕੇ ਰਜਿਸਟਰ ਕਰਦਾ ਹੈ, ਰਿਕਲੇਮ ਬੀਟ ਮਾਲਕ ਦੀ ਜਾਨ ਨਹੀਂ ਵਧਾਉਂਦਾ: ਹਰ ਬੀਟ 'ਚ ਸਿਰਫ਼ ਇੱਕ ਵਾਰ ਅੱਪਗ੍ਰੇਡ ਕਰਨ ਦੀ ਕੋਸ਼ਿਸ਼ ਕੀਤੀ ਜਾਂਦੀ ਹੈ, ਮਾਲਕ ਰਿਲੀਜ਼ ਹੋ ਚੁੱਕੇ ਹੋਣ 'ਤੇ ਇਹ ਨਾ-ਓਪਰੇਸ਼ਨ ਬਣ ਜਾਂਦਾ ਹੈ, `is_alive` ਅਤੇ `has_reclaim` ਦੋਵੇਂ `false` ਫਿਰਾਦਾ ਕਰਦੇ ਹਨ, ਆਇਡਲ ਲੂਪ ਇਸ 'ਤੇ ਅਧਾਰ ਕੇ ਅਸੀਮਿਤ ਕਾਲ ਲਈ ਰੁਕ ਜਾਂਦਾ ਹੈ। `new` ਮਾਲਕ ਨੂੰ ਵਿੰਡ ਕਰਦਾ ਹੈ, `is_alive` ਸਿੱਧਾ ਲਾਈਵ ਚੈੱਕ ਕਰਦਾ ਹੈ।

### ਬਲਾਕਿੰਗ ਪੂਲ

blocking pool ਆਮ ਤੌਰ 'ਤੇ `std` feature ਦੇ ਥੱਲੇ ਹੈ. `BlockingPool` first `spawn` ਉੱਤੇ first worker thread create ਕਰਦਾ ਹੈ, ਅਤੇ `idle_timeout` ਤੋਂ ਵੱਧ idle ਰਹੇ thread ਆਪੇ exit ਕਰਦੇ ਹਨ.

- `new(cfg)`, `with_wake(cfg, wake)`: ਕਨਫਿਗ ਦੇ ਅਨੁਸਾਰ ਪੂਲ ਬਣਾਉਂਦੇ ਹਨ, ਦੂਜਾ ਲੂਪ ਵੇਕ ਸੋਰਸ ਸਮੇਤ ਹੈ।
- `spawn`: ਕਲੋਜ਼ਰ ਜਮ੍ਹਾਂ ਕਰਨਾ ਅਤੇ `BlockingHandle<R>` ਵਾਪਸ ਕਰਨਾ।
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: ਕਾਊਂਟ ਦੇਖਣਾ ਜਾਂ ਪੂਲ ਬੰਦ ਕਰਨਾ।
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: default limit `DEFAULT_MAX_THREAD`, default idle `DEFAULT_IDLE_TIMEOUT`; `worker_init` ਹਰ worker thread ਦੁਆਰਾ first task ਤੋਂ ਪਹਿਲਾਂ ਇੱਕ ਵਾਰ execute ਕੀਤਾ ਜਾਣ ਵਾਲਾ hook ਹੈ, default no-op ਹੈ, platform ਇਸਦਾ ਉਪਯੋਗ energy-efficient core binding ਜਾਂ background QoS set ਕਰਨ ਲਈ ਕਰ ਸਕਦਾ ਹੈ.
- `BlockingHandle` `Future<Output = io::Result<R>>` ਅਦਾ ਕਰਦਾ ਹੈ, `is_finished`, `cancel` ਅਤੇ `abort` ਦੇਂਦਾ ਹੈ, ਹੈਂਡਲ ਛੁਡਾਉਣਾ ਟਾਸਕ ਕੈਂਸਲ ਕਰ ਦਿੰਦਾ ਹੈ।
- `spawn_blocking` ਅਤੇ `try_spawn_blocking`: ਮੌਜੂਦਾ ਐਂਟਰਡ ਕੰਟੈਕਸਟ ਵਿੱਚ ਕਲੋਜ਼ਰ ਜਮ੍ਹਾਂ ਕਰਨਾ।

### ਕ੍ਰੋਸ-ਕੋਰ ਵੇਕਅਪ ਅਤੇ ਐਰਰ

`WakeDrainQueue` ਮਾਲਕ ਥ੍ਰੈਡ ਪਾਸੇ ਦਾ ਟਿਕਟ ਇਨਬੌਕਸ ਹੈ, `set_remote_wake` ਲੂਪ ਵੇਕ ਸੋਰਸ ਇੰਸਟੋਲ ਕਰਦਾ ਹੈ; `WakeReturn` ਰਿਮੋਟ ਥ੍ਰੈਡ ਨੂੰ ਦਿੱਤੇ ਜਾਣ ਵਾਲਾ ਪ੍ਰੋਡਿਊਸਰ ਹੱਂਡਲ ਹੈ।

ਕਰਾਸ-ਕੋਰ ਟਿਕਟ ਸਿੱਧੇ ਟਾਸਕ ਰਿਕਾਰਡ ਦੇ ਇਨਬਾਕਸ ਪੁਆਇੰਟਰ ’ਤੇ ਪਹੁੰਚਦੇ ਹਨ, ਬਿਨਾਂ ਕਿਸੇ ਰਜਿਸਟਰੀ ਵਿੱਚੋਂ ਲੰਘੇ ਜਾਂ ਲੌਕ ਲਗਾਏ। ਇਨਬਾਕਸ ਨੂੰ ਜਨਰੇਸ਼ਨ ਅਨੁਸਾਰ ਮੁੜ ਵਰਤਿਆ ਜਾਂਦਾ ਹੈ; ਗਲਤ ਜਨਰੇਸ਼ਨ ਵਾਲੇ ਟਿਕਟ ਬਿਨਾਂ ਬਦਲਾਅ ਦੇ ਭੇਜਣ ਵਾਲੇ ਕੋਲ ਵਾਪਸ ਕਰ ਦਿੱਤੇ ਜਾਂਦੇ ਹਨ, ਇਸ ਲਈ ਦੇਰ ਨਾਲ ਆਉਣ ਵਾਲੇ ਵੇਕਰ ਨਵੇਂ ਕੰਟੈਕਸਟ ਵਿੱਚ ਨਹੀਂ ਲਿਖੇ ਜਾਂਦੇ। ਕੰਟੈਕਸਟ ਨਸ਼ਟ ਹੋਣ ’ਤੇ ਇਨਬਾਕਸ ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਰੱਦ ਕਰਨ ਬਜਾਏ ਪ੍ਰੋਸੈਸ-ਅੰਦਰੂਨੀ ਮੁੜ-ਵਰਤੋਂ ਪੂਲ ਵਿੱਚ ਵਾਪਸ ਆ ਜਾਂਦਾ ਹੈ।

`ExecError` task cancellation, task panic, missing executor ਅਤੇ executor closed ਨੂੰ ਵੱਖ ਕਰਦਾ ਹੈ; `std` ਵਿੱਚ ਇਹ `std::io::Error` ਵਿੱਚ convert ਹੁੰਦਾ ਹੈ, bare-metal ਵਿੱਚ `hio_trait::IoError` ਵਿੱਚ, ਅਤੇ specific cause raw system-code field ਵਿੱਚ encode ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਇਸ ਲਈ `JoinResultExt` ਅਜੇ ਵੀ cancellation ਅਤੇ panic ਨੂੰ ਵੱਖ ਕਰ ਸਕਦਾ ਹੈ. `TaskWakeRef` 8-byte zero-atomic handle ਰਹਿੰਦਾ ਹੈ, `TaskHdr` 56-byte ਰਹਿੰਦਾ ਹੈ, ਅਤੇ ਦੋਵੇਂ compile-time `assert_size!` ਦੁਆਰਾ pin ਕੀਤੇ ਜਾਂਦੇ ਹਨ.

## ਪ੍ਰਿਧਾਨ ਮੁਲਾਂਕਣ ਵੇਰਵਾ

${ ./bench/detail.md }
