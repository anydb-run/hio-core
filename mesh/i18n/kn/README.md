# hio_mesh

hio ರನ್‌ಟೈಮ್‌ನ ಕ್ರಾಸ್-ಕೋರ್ ಸಂವಹನ ಪರಮರ್ಪ, ಷೇರ್-ಮೆಮೋರಿ ಮಲ್ಟಿ-ಕೋರ್ ಮತ್ತು ಥ್ರೀಡ್-ಬೌಂಡ್ಡ್ಡ್ ರನ್‌ಟೈಮ್‌ಗಳಿಗೆ ವಿನ್ಯಾಸಗೊಳಿಸಲಾಗಿದೆ. ಇದು ಪ್ರತಿ ಕೋರ್ ಜೋಡಿಗೆ ಒಂದು ದಿಕ್ಕುಬದ್ಧ ಒಂಟಿ-ಉತ್ಪಾದಕ ಒಂಟಿ-ಸೇವಕ ಚಾನೆಲ್ ನಿರ್ವಹಿಸುತ್ತದೆ, ಪ್ರತಿ ಕೋರಿಗೆ ಬಾಹ್ಯ ಉತ್ಪಾದಕರು ಸಮಾನಾಕಾಲಿಕವಾಗಿ ಬರೆಯಬಹುದಾದ ಒಂದು ಇನ್‌ಬಾಕ್ಸ್ ನಿರ್ವಹಿಸುತ್ತದೆ, ಮತ್ತು ಸ್ಲೀಪ್-ಇಜ್ ನಿರ್ವಹಣೆಯ ಮೂಲಕ ಕ್ರಾಸ್-ಕೋರ್ ವೇಕ್‌ಅಪ್‌ಗಳನ್ನು ನಿರ್ವಹಿಸುತ್ತದೆ.

ಚಾನೆಲ್‌ಗಳು ಮತ್ತು ಇನ್‌ಬಾಕ್ಸ್‌ಗಳ ಮೇಲೆ ಮೂರು ಉಪಸಿಸ್ಟಮ್‌ಗಳನ್ನು ಒದಗಿಸಲಾಗಿದೆ: `SockDispatcher` ಲಿಸನ್ ಪಕ್ಷದಿಂದ ಪಡೆದ ಅನ್‌ಬೈಂಡ್ ಸಾಕೆಟ್‌ಗಳನ್ನು ಲೋಡ್ ವಿತರಣೆಯ ಆಧಾರದ ಮೇಲೆ ವಿವಿಧ ಕೋರ್‌ಗಳಿಗೆ ಹಂಚುತ್ತದೆ; `SpawnHub` ಕೋರ್‌ಗಳಿಗೆ ಅನುಗುಣವಾಗಿ ಇನ್‌ಬಾಕ್ಸ್‌ಗಳನ್ನು ಸ್ಥಾಪಿಸಿ ಅವುಗಳನ್ನು ವರ್ಕರ್‌ಗಳು ಮತ್ತು ಕ್ಲೈಂಟ್‌ಗಳಾಗಿ ವಿಭಜಿಸುತ್ತದೆ; `SpawnClient::spawn_on` `!Send` ಫ್ಯೂಚರ್‌ಗಳನ್ನು ನಿರ್ದಿಷ್ಟ ಕೋರ್‌ಗೆ ಕಾರ್ಯನಿರ್ವಹಣೆಗಾಗಿ ಕಳುಹಿಸುತ್ತದೆ; `Sharded<T>` ಪ್ರತಿಯೊಂದು ಕೋರ್‌ಗೂ ಅದರ ಸ್ವಂತ ಥ್ರೆಡ್‌ನಲ್ಲಿ ಒಂದು `!Send` ಸರ್ವಿಸ್ ಇನ್‌ಸ್ಟಾನ್ಸ್‌ನ್ನು ಹೊಂದಿರುತ್ತದೆ ಮತ್ತು ಕೋರ್‌ಗಳ ನಡುವಿನ ಕರೆಗಳಿಗೆ ಪ್ರವೇಶಬಿಂದುಗಳನ್ನು ಒದಗಿಸುತ್ತದೆ. `Sharded` ನೇರವಾಗಿ ಪ್ರತಿಯೊಂದು ಶಾರ್ಡ್‌ನೊಳಗಿನ `SpawnInbox` ಮತ್ತು ವೇಕ್ ಸ್ಲಾಟ್ `WakeSlot` ಅನ್ನು ಬಳಸುತ್ತದೆ; `SpawnHub` ಅಥವಾ `WakeMatrix` ಮೂಲಕ ಹಾದುಹೋಗುವುದಿಲ್ಲ. ಈ ಎಲ್ಲ ಮಾರ್ಗಗಳು ಒಡೆತನವನ್ನು ಮಾತ್ರ ವರ್ಗಾಯಿಸುತ್ತವೆ, ಟಾಸ್ಕ್ ಸ್ಥಿತಿಯನ್ನು ಹಂಚಿಕೊಳ್ಳುವುದಿಲ್ಲ.

## ಪ್ರಮುಖ ವಿಶೇಷಣಗಳು

- ಲೇಜಿ ಅಲೋಕೇಶನ್ ಮಾಡುವ ಏಕಮುಖಿ SPSC ಮ್ಯಾಟ್ರಿಕ್ಸ್: `MeshSpscMatrix::new(core_cnt, ring_cap)` `core_cnt²` `CachePad<LazySpscRing<T>>` ಹೆಡರ್‌ಗಳನ್ನು ಮಾತ್ರ ಅಲೋಕೇಟ್ ಮಾಡುತ್ತದೆ, ಸ್ಲಾಟ್ ಆಯ್ನಿಯನ್ನು ಮೊದಲ ಬಾರಿ ಬರೆಯುವಾಗಲೇ ಅಲೋಕೇಟ್ ಮಾಡಲಾಗುತ್ತದೆ. ಸಂವಹನ ಮಾಡದ ಏಕಮುಖಿ ಜೋಡಿಗಳು ಮತ್ತು ಬಳಸದ ಡಯಾಗನಲ್‌ಗಳು ಸ್ಲಾಟ್ ಮೆಮೊರಿಯನ್ನು ಆಕ್ರಮಿಸುವುದಿಲ್ಲ. `CachePad` x86_64 ಮತ್ತು aarch64 ಮೇಲೆ 128 ಬೈಟ್ ಅಲೈನ್ಮೆಂಟ್‌ಗೆ ಹೊಂದಿದೆ, ಪಕ್ಕದ ಏಕಮುಖಿ ಜೋಡಿಗಳು ಪರಸ್ಪರ ಕಾಚ್ ಲೈನ್‌ಗಳಿಗಾಗಿ ಸ್ಪರ್ಧಿಸುವುದಿಲ್ಲ. ಮ್ಯಾಟ್ರಿಕ್ಸ್ `!Sync`, `split` ಕೋರ್‌ವಾರು ಏಕೈಕ `CoreEndpoint` ಅನ್ನು ಕತ್ತರಿಸುತ್ತದೆ; ಎಂಡ್‌ಪಾಯಿಂಟ್ `Send` ಆದರೆ `!Sync`, ಪ್ರತಿ ರಿಂಗ್‌ಗೆ ಒಂದೇ ಒಂದು ಪ್ರೊಡ್ಯೂಸರ್ ಥ್ರೆಡ್ ಮತ್ತು ಒಂದೇ ಒಂದು ಕನ್ಸೂಮರ್ ಥ್ರೆಡ್ ಇರುವುದನ್ನು ಖಚಿತಪಡಿಸುತ್ತದೆ.
- ಪ್ಯಾಕೇಜ್ ಮಾಡದ MPSC ಇನ್‌ಬಾಕ್ಸ್ (ಸೆಗ್‌ಮೆಂಟೆಡ್): `MpscInbox<T>` ಮೌಲ್ಯಗಳನ್ನು ನೇರವಾಗಿ `hio_queue::MpscSeg<T>` ನಲ್ಲಿ ಸಂಗ್ರಹಿಸುತ್ತದೆ. ಮೊದಲ ಬಾರಿಗೆ ಕ್ಯೂಗೆ ಸೇರಿಸುವ ಮೊದಲು ಯಾವುದೇ ಆಲೋಕನೆ ಮಾಡುವುದಿಲ್ಲ; ಸ್ಥಿರ ಟ್ರಾಫಿಕ್‌ನಲ್ಲಿ 64 ಸ್ಲಾಟ್‌ಗಳ ಬ್ಲಾಕ್‌ಗಳನ್ನು ಮರುಬಳಕೆ ಮಾಡಿ ಎರಡು ಬ್ಯಾಕಪ್ ಬ್ಲಾಕ್‌ಗಳನ್ನು ಉಳಿಸುತ್ತದೆ, ಹೀಗಾಗಿ ಪ್ರತಿ ಸಂದೇಶಕ್ಕೆ ಬಾಕ್ಸಿಂಗ್ ಮಾಡುವ ಅಗತ್ಯವಿಲ್ಲ. ಕ್ಯೂಗೆ ಸೇರಿಸುವಾಗ ಮೊದಲು `pending_cnt.fetch_add(1, Release)` ಮಾಡಿ ನಂತರ ಮೌಲ್ಯವನ್ನು ಬರೆಯುತ್ತದೆ; ಸ್ಲೀಪ್ ಎಜ್ಜಿನ ಮರುಪರಿಶೀಲನೆ ಪ್ರಕಟವಾಗುತ್ತಿರುವ ಎಲಿಮೆಂಟ್‌ಗಳನ್ನು ತಪ್ಪಿಸುವುದಿಲ್ಲ. `try_pop` ಮೌಲ್ಯವನ್ನು ತೆಗೆದ ನಂತರ `fetch_sub(1, Release)` ಮಾಡುತ್ತದೆ; ಸ್ಥಾನ ಕಾಯ್ದುಕೊಂಡಿದ್ದರೂ ಇನ್ನೂ ಪ್ರಕಟವಾಗದ ಎಲಿಮೆಂಟ್‌ಗಳನ್ನು ಎದುರಿಸಿದಾಗ ಸ್ಪಿನ್ ಮಾಡದೆ ಬ್ಯಾಕ್‌ಆಫ್ ಮಾಡುತ್ತದೆ; `trim_spare` ಬ್ಯಾಕಪ್ ಬ್ಲಾಕ್‌ಗಳನ್ನು ಹಿಂತಿರುಗಿಸಬಲ್ಲದು. ಪ್ರೊಡ್ಯೂಸರ್ ಹ್ಯಾಂಡಲ್‌ಗಳಾದ `MpscPush<'_, T>` ಮತ್ತು `InboxTx<T>` ಹಲವು ಪ್ರೊಡ್ಯೂಸರ್‌ಗಳ ಹಂಚಿಕೆ ಬರವಣಿಗೆಯನ್ನು ಬೆಂಬಲಿಸಲು `Sync` ಅನ್ನು ಅನುಷ್ಠಾನಗೊಳಿಸುತ್ತವೆ. `InboxRx<T>` ಮತ್ತು `MpscInbox` ಏಕ-ಬೈಟ್ ಲಾಕ್‌ರಹಿತ ವೇಕ್ ಸ್ಲಾಟ್ `InboxWaker` ಮೂಲಕ ಪೋಲಿಂಗ್ ರಹಿತ `recv_async` ಮತ್ತು `drain_async` ಅನ್ನು ಒದಗಿಸುತ್ತವೆ.
- ಸ್ಲೀಪ್-ಇಜ್ ವೇಕ್: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` ನಾಲ್ಕು ಸ್ಥಿತಿಗಳ ಮೂಲಕ ಎರಡೂ ಬದಿಗಳನ್ನು ನಿರ್ವಹಿಸುತ್ತದೆ, ಸ್ಥಿತಿ ಮುಚ್ಚಳ `hio_queue::SleepGate` ಅನ್ನು ಪುನಃಬಳಕೆ ಮಾಡುತ್ತದೆ, ಎಕ್ಸ್‌ಯೂಟರ್ ಮತ್ತು ಇತರೆ hio ಘಟಕಗಳೊಂದಿಗೆ ಒಂದೇ Dekker ಇಜ್‌ನನ್ನು ಮುಚ್ಚಿರುತ್ತದೆ. ಉತ್ಪಾದಕ ಮೊದಲು ಸಂದೇಶ ಪ್ರಕಟಿಸಿ, `light_barrier` ನಡೆಸಿದ ನಂತರ ಸ್ಥಿತಿಯನ್ನು ಓದುತ್ತದೆ; `CORE_SLEEPING -> CORE_PENDING` ಒಂದೇ ಸಂಕೀರ್ಣ ಇಜ್‌ನಲ್ಲಿ ಮಾತ್ರ `RemoteWake` ಅನ್ನು ಕರೆಯುವುದರಿಂದ ಕರ್ನಲ್‌ಗೆ ಪ್ರವೇಶಿಸುತ್ತದೆ, ಬ್ಯಾಕ್‌ಎಂಡ್ ಸ್ವೀಕರಿಸಿದ ನಂತರ ಮಾತ್ರ `CORE_NOTIFIED` ಇಡುತ್ತದೆ. `CORE_PENDING` ಕ್ಕೆ ಸಿಕ್ಕ ಉತ್ಪಾದಕ ಈ claim ಮುಗಿಯುವವರೆಗೆ ಕಾಯುತ್ತದೆ, ಡೆಲಿವರ್ ಆಗದ claim ಅನ್ನು notified ಎಂದು ಪರಿಗಣಿಸುವುದಿಲ್ಲ; ವೇಕ್‌ಅಪ್ ವಿಫಲವಾದರೆ ಇಜ್ ಅನ್ನು `CORE_SLEEPING` ಗೆ ಹಿಂತಿರುಗಿಸುತ್ತದೆ, ಮುಂದಿನ ಉತ್ಪಾದಕ (ಅಥವಾ ಕರೆಯುವವನು ಮರುಪ್ರಯತ್ನ) ಮತ್ತೆ ವೇಕ್‌ಅಪ್ ಆರಂಭಿಸುತ್ತದೆ. ಸೇವಕ `prepare_sleep` ಮೊದಲು ಸ್ಲೀಪ್ ಸ್ಥಿತಿಗೆ ಪ್ರವೇಶಿಸುತ್ತದೆ (ಈ ಕ್ರಿಯೆಯು ತನ್ನself ಫುಲ್-ಪ್ರೊಸೆಸ್ ರೈಟ್ ಬಫರ್ ಫ್ಲಶ್ ಒಳಗೊಂಡಿರುತ್ತದೆ), ನಂತರ ಕ್ಯೂ ಮರುಪರಿಶೀಲಿಸುತ್ತದೆ, ನಿಜವಾಗಿಯೂ ಕೆಲಸ ಇಲ್ಲದಿದ್ದರೆ ಮಾತ್ರ ಸಸ್‌ಪೆಂಡ್ ಮಾಡಲು ಅನುಮತಿಸಲಾಗುತ್ತದೆ; ಸಸ್‌ಪೆಂಡ್ ಮರಳಿದ ನಂತರ `finish_sleep` ಕರೆಯಲಾಗುತ್ತದೆ. `WakeMatrix<R>` ಪ್ರತಿ ಕೋರಿಗೆ ಒಂದು ಸ್ವತಂತ್ರ cache-line ಆಲೈನ್ಡ್ ಗೇಟ್ ಇಡುತ್ತದೆ, `new` ಮೂಲಕ ಸ್ವತಂತ್ರವಾಗಿ ಸ್ಥಿತಿ ಸೃಷ್ಟಿಸಬಹುದು ಅಥವಾ `new_with_state` ಮೂಲಕ ಎಕ್ಸ್‌ಯೂಟರ್‌ನ `CoreState` ಅನ್ನು ಹಂಚಿಕೊಳ್ಳಬಹುದು.
- `!Send` ಫ್ಯೂಚರ್‌ಗಳ ದೂರಸ್ಥ ಕಾರ್ಯನಿರ್ವಹಣೆ: `SpawnClient::spawn_on` ನ ನಿರ್ಬಂಧಗಳು `F: AsyncFnOnce() -> T + Send + 'static` ಮತ್ತು `T: Send + 'static`. ಕ್ಲೋಚರ್‌ನ ಸಂದರ್ಭ ಮತ್ತು ಔಟ್‌ಪುಟ್ ಥ್ರೆಡ್‌ಗಳ ನಡುವೆ ದಾಟಬೇಕು; ಗುರಿ ಕೋರ್‌ನಲ್ಲಿ ನಿರ್ಮಿಸಲಾದ ಫ್ಯೂಚರ್ `!Send` ಆಗಿರಬಹುದು ಮತ್ತು `Rc`, `Cell`, `RefCell` ಅನ್ನು ಹೊಂದಿರಬಹುದು. ಗುರಿ ಕೋರ್‌ನ ಥ್ರೆಡ್ `CoreContext` ಗೆ ಪ್ರವೇಶಿಸಿದ ನಂತರ ಕ್ಲೋಚರ್ ಅನ್ನು ಕಾರ್ಯಗತಗೊಳಿಸಿ, `try_spawn_local` ಮೂಲಕ ಫ್ಯೂಚರ್ ಅನ್ನು ಶೆಡ್ಯೂಲ್ ಮಾಡುತ್ತದೆ; ಪ್ಯಾನಿಕ್‌ಗಳನ್ನು ಹಿಡಿದು `MeshError::TaskPanicked` ಆಗಿ ಪರಿವರ್ತಿಸಲಾಗುತ್ತದೆ. ಫಲಿತಾಂಶವನ್ನು `RemoteJoinHandle<T>` ಮೂಲಕ ಹಿಂತಿರುಗಿಸಲಾಗುತ್ತದೆ. ಈ ಹ್ಯಾಂಡಲ್ `hio_queue::Oneshot` ಆಧಾರಿತ ಲಾಕ್‌ರಹಿತ ಏಕ-ಮೌಲ್ಯ ಚಾನೆಲ್ ಆಗಿದೆ. ಗುರಿ ಕೋರ್ ಫಲಿತಾಂಶವನ್ನು ಪ್ರಸಾರಿಸುವಾಗ ಲಾಕ್ ಮಾಡುವುದಿಲ್ಲ; ಅದನ್ನು ಮೂಲ ಕೋರ್, ಮೂರನೇ ಕೋರ್ ಅಥವಾ ಹೊರಗಿನ ಎಕ್ಸೆಕ್ಯೂಟರ್‌ನಲ್ಲಿ ಕಾಯುತ್ತಾ ಇರಬಹುದು. ಹ್ಯಾಂಡಲ್ ಅನ್ನು ತ್ಯಜಿಸಿದರೆ ಕಾಯುವಿಕೆಯನ್ನು ಮಾತ್ರ ರದ್ದುಪಡಿಸುತ್ತದೆ, ಟಾಸ್ಕ್ ಅನ್ನು ರದ್ದುಪಡಿಸುವುದಿಲ್ಲ. ಟಾಸ್ಕ್ ಮೊದಲು ಕ್ಯೂಗೆ ಸೇರಿ ನಂತರ ವೇಕ್ ಮಾಡಲಾಗುತ್ತದೆ. ಆದ್ದರಿಂದ `spawn_on` `(RemoteJoinHandle<T>, Result<()>)` ಅನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ: ಹೊರಪದರವು ಟಾಸ್ಕ್ ಇನ್ನೂ ಕ್ಯೂಗೆ ಸೇರಿಲ್ಲ ಎಂಬುದನ್ನು ಸೂಚಿಸುತ್ತದೆ; ಒಳಪದರವು ಕ್ಯೂಗೆ ಸೇರಿದ ಟಾಸ್ಕ್‌ನ ವೇಕ್ ಫಲಿತಾಂಶವನ್ನು ವರದಿ ಮಾಡುತ್ತದೆ. ವೇಕ್ ವಿಫಲವಾದರೆ `MeshError::WakeFailed` ಹಿಂತಿರುಗುತ್ತದೆ; ಟಾಸ್ಕ್ ಇನ್ನೂ ಇನ್‌ಬಾಕ್ಸ್‌ನಲ್ಲಿರುತ್ತದೆ ಮತ್ತು ಹ್ಯಾಂಡಲ್ ಮಾನ್ಯವಾಗಿಯೇ ಉಳಿಯುತ್ತದೆ. ಕರೆ ಮಾಡುವವನು `SpawnClient::notify` ಬಳಸಿ ವೇಕ್ ಅನ್ನು ಮರುಪ್ರಯತ್ನಿಸಿದ ನಂತರ ಸಾಮಾನ್ಯವಾಗಿ ಹ್ಯಾಂಡಲ್ ಅನ್ನು await ಮಾಡಿ ಫಲಿತಾಂಶವನ್ನು ಪಡೆಯಬಹುದು; ಮರುಕಳಿಸಿ ಕಳುಹಿಸುವ ಅಗತ್ಯವಿಲ್ಲ ಮತ್ತು ಫಲಿತಾಂಶವೂ ಕಳೆದುಹೋಗುವುದಿಲ್ಲ.
- ಸಮಮಿತ ಶಾರ್ಡಿಂಗ್ ಕಂಟೇನರ್: `Sharded<T>` ಪ್ರತಿಯೊಂದು ಕೋರ್‌ಗೂ ಅದರ ಸ್ವಂತ ಥ್ರೆಡ್‌ನಲ್ಲಿ ಒಂದು `!Send` ಸರ್ವಿಸ್ ಇನ್‌ಸ್ಟಾನ್ಸ್ ಅನ್ನು ನಿರ್ಮಿಸುತ್ತದೆ. `invoke_on` / `invoke_on_all` / `map_reduce` ಕೋರ್‌ಗಳ ನಡುವೆ ಕರೆಗಳನ್ನು ನಡೆಸಿ ಫಲಿತಾಂಶಗಳನ್ನು ಒಟ್ಟುಗೂಡಿಸುತ್ತವೆ; `stop` ಮೊದಲು ಟಾಸ್ಕ್‌ಗಳನ್ನು ಖಾಲಿಗೊಳಿಸಿ ನಂತರ ಒಂದೊಂದಾಗಿ ರಿಸೋರ್ಸ್‌ಗಳನ್ನು ವಾಪಸ್ ಪಡೆಯುತ್ತದೆ. `invoke_on` ಒಮ್ಮೆ ಮಾತ್ರ ವೇಕ್ ಸಂದೇಶವನ್ನು ಕಳುಹಿಸುತ್ತದೆ: ಟಾಸ್ಕ್ ಆ ಶಾರ್ಡ್‌ನ `SpawnInbox` ಗೆ ಬರೆದ ನಂತರ, ಶಾರ್ಡ್‌ನ ಸ್ವಂತ ರೂಟ್ ವೇಕರ್ ಗುರಿ Future ಅನ್ನು ಗುರುತಿಸಿ ಲೂಪ್ ಅನ್ನು ಒಂದೇ ಸಮಯದಲ್ಲಿ ವೇಕ್ ಮಾಡುತ್ತದೆ. ಶಾರ್ಡ್ ಲೂಪ್ ಮತ್ತು ಸ್ಟಾಪ್ ಸಿಗ್ನಲ್ ಒಂದೇ ಒಳಗಿನ ಲಾಕ್‌ರಹಿತ ವೇಕ್ ಸ್ಲಾಟ್ `WakeSlot` ಅನ್ನು ಹಂಚಿಕೊಳ್ಳುತ್ತವೆ. ಹಳೆಯ ವೇಕರ್ ಅನ್ನು ಬದಲಾಯಿಸುವಾಗ ಅದನ್ನು ಕೇವಲ ರಿಟೈರ್‌ಮೆಂಟ್ ಲಿಂಕ್‌ಡ್ ಲಿಸ್ಟ್‌ಗೆ ಅಂಟಿಸಲಾಗುತ್ತದೆ; ಸ್ಲಾಟ್ ಡಿಸ್ಟ್ರಕ್ಟ್ ಆದಾಗ ಮಾತ್ರ ಸಂಪನ್ಮೂಲ ಬಿಡುಗಡೆಯಾಗುತ್ತದೆ. ಪ್ರಾರಂಭ ಪ್ರವೇಶಬಿಂದುಗಳು ಮೂರು ಹಂತಗಳಲ್ಲಿವೆ: `start_with` ಏಕ-ಯೂನಿಟ್ ಪ್ಯಾರಾಮೀಟರ್‌ನೊಂದಿಗೆ ಪ್ರಾರಂಭಿಸುತ್ತದೆ; `start_with_arg` ಪ್ರತಿ ಕೋರ್‌ಗೆ ಪ್ಯಾರಾಮೀಟರ್‌ಗಳನ್ನು ಸ್ವೀಕರಿಸುತ್ತದೆ; `start_with_enter` ಡ್ರೈವರ್ ಸ್ಥಾಪನೆಯಾದ ನಂತರ ಕೆಲಸದ ಥ್ರೆಡ್‌ನ ಜೀವಿತಾವಧಿಯವರೆಗೆ ಉಳಿಯುವ ಎಂಟ್ರಿ ಗಾರ್ಡ್ ಅನ್ನು ಅಳವಡಿಸಿ, `init` ಮತ್ತು ಎಲ್ಲ ಕರೆಗಳನ್ನು ಮರುಬರೆಯುತ್ತದೆ. `start_with_enter_tick` ಶಾರ್ಡ್ ಎಕ್ಸೆಕ್ಯೂಟರ್‌ಗೆ ಕರೆ ಮಾಡುವವನ ರನ್‌ಟೈಮ್ ಟೈಮರ್ ಸ್ಕೇಲ್ ಅನ್ನು ಮುಂದುವರಿಸಲು ಅನುವು ಮಾಡುತ್ತದೆ. `core_cnt`, `stop` ಮತ್ತು `stop_blocking` ಕ್ರಮವಾಗಿ ಶಾರ್ಡ್‌ಗಳ ಸಂಖ್ಯೆ, ಅಸಿಂಕ್ರೋನಸ್ ಮತ್ತು ಸಿಂಕ್ರೋನಸ್ ಸ್ಟಾಪ್ ಸ್ಥಿತಿಗಳನ್ನು ಪರಿಶೀಲಿಸುತ್ತವೆ.
- ಸಾಕೆಟ್ ವಿತರಣೆ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ಕೋರ್ ಸಂಖ್ಯೆ, ರಿಂಗ್ ಸಾಮರ್ಥ್ಯ, ವೇಕ್ ಮ್ಯಾಟ್ರಿಕ್ಸ್ ಮತ್ತು ಆಯ್ಕೆ ನೀತಿಯನ್ನು ಸ್ಥಿರಗೊಳಿಸುತ್ತದೆ; `split` ಪ್ರತಿ ಕೋರ್‌ಗೆ ಒಂದು `SockCorePort`, ಹಂಚಿಕೆಯ `Arc<CoreLoadTable>` ಮತ್ತು `Arc<WakeMatrix<R>>` ಅನ್ನು ನೀಡುತ್ತದೆ. `CoreLoadTable` ಪ್ರತಿ ಕೋರ್‌ಗೆ ಒಂದು ಕ್ಯಾಶ್-ಲೈನ್ ಅಲೈನ್ ಮಾಡಿದ `AtomicU32` ಅನ್ನು ಹೊಂದಿರುತ್ತದೆ; `SelectPolicy::PowerOfTwo` ಕೇವಲ ಎರಡು ರಿಲ್ಯಾಕ್ಸ್ಡ್ ಓದುಗಳನ್ನು ನಡೆಸಿ ಸ್ಥಿರ ಸಮಯದಲ್ಲಿ ಗುರಿಯನ್ನು ಆಯ್ಕೆಮಾಡುತ್ತದೆ; `RoundRobin` ಪೋರ್ಟ್‌ಗೆ ಸ್ವಂತ ಕರ್ಸರ್ ಅನ್ನು ಬಳಸುತ್ತದೆ; `LeastLoaded` ರೇಖೀಯವಾಗಿ ಸ್ಕ್ಯಾನ್ ಮಾಡುತ್ತದೆ; ಯಾದೃಚ್ಛಿಕ ಮೂಲವು `fastrand::Rng` ಆಗಿದ್ದು, ಸೀಡ್‌ನ್ನು ಕರೆಯುವವರು ನೀಡುತ್ತಾರೆ. ಪ್ರತಿ ವಿತರಣೆಯಲ್ಲಿ ಮೊದಲು `OwnedConnGuard::acquire` ಗುರಿ ಲೋಡ್ ಸ್ಲಾಟ್ ಅನ್ನು ಆಕ್ರಮಿಸುತ್ತದೆ; ರಿಂಗ್ ತುಂಬಿದಾಗ, ರದ್ದುಗೊಳಿಸಿದಾಗ ಅಥವಾ ಮುಚ್ಚಿದಾಗ ಎನ್ವೆಲಪ್ ವಿನಾಶದೊಂದಿಗೆ ಸ್ವಯಂಚಾಲಿತವಾಗಿ ಹಿಂದಕ್ಕೆ ತೆಗೆದುಕೊಳ್ಳುತ್ತದೆ. ಗುರಿ ಕೋರ್ `try_recv_from` ಅಥವಾ `drain_inbox` ಮೂಲಕ `AdoptedSock<S>` ಪಡೆಯುತ್ತದೆ; ಸಾಕೆಟ್ ಜೀವಿತಾವಧಿಯಲ್ಲಿ ಲೋಡ್ ಎಣಿಕೆ ಕಾಯ್ದುಕೊಳ್ಳುತ್ತದೆ, ಗಾರ್ಡ್ ಬಿಡುಗಡೆಯಾದ ನಂತರ ಆ ಕೋರ್‌ನ ಎಣಿಕೆಯನ್ನು ಒಂದು ಕಡಿಮೆ ಮಾಡುತ್ತದೆ, ಇತರ ಸಂಪರ್ಕಗಳಿಲ್ಲದಿದ್ದರೆ ಶೂನ್ಯಕ್ಕೆ ಇಳಿಸುತ್ತದೆ. `dispatch_to` ನೇರವಾಗಿ ನಿರ್ದಿಷ್ಟ ಕೋರ್‌ಗೆ ಕಳುಹಿಸುತ್ತದೆ; `try_recv_envelope_from` ಗಾರ್ಡ್‌ನೊಂದಿಗೆ `SockEnvelope<S>` ವಾಪಸ್ ಪಡೆಯುತ್ತದೆ; `new_from_remote_li` ಪ್ರತಿ ಕೋರ್‌ನ ವೇಕ್ ಹ್ಯಾಂಡಲ್‌ಗಳನ್ನು ಬಳಸಿ ನೇರವಾಗಿ ವಿತರಕವನ್ನು ನಿರ್ಮಿಸುತ್ತದೆ; `load_table` / `wake_gate` / `has_pending` ಕಾರ್ಯ ತಂತುಗಳು ಪರಿಶೀಲಿಸಲು ಒದಗಿಸುತ್ತವೆ.

## ಫೈಲ್ ವಿನ್ಯಾಸ

- `src/lib.rs`: ಮಾಡ್ಯೂಲ್ ಘೋಷಣೆ, ಕ್ರೇಟ್ ರೂಟ್ ರೀ-ಎಕ್ಸ್‌ಪೋರ್ಟ್, ಕ್ರೇಟ್-ಲೆವಲ್ ಡಾಕ್ಯುಮೆಂಟೇಶನ್ ಮತ್ತು ಗ್ಲೋಬಲ್ ಲಿಂಟ್ ನಿರ್ಬಂಧಗಳು.
- `src/error.rs`: `MeshError` ನಿರ್ದಿಷ್ಟ ಫೇಲ್ ಬ್ರಾಂಚ್‌ಗಳು ಮತ್ತು `Result<T>` ಅಲ್ಯಾಸಿ.
- `src/spsc.rs`: `MeshSpscMatrix` ಮತ್ತು ಪ್ರತಿ-ಕೋರ್ ಎಂಡ್‌ಪಾಯಿಂಟ್ `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ಮತ್ತು ಪ್ರೊಡ್ಯೂಸರ್ ಹ್ಯಾಂಡಲ್ `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` ನಾಲ್ಕು-ಸ್ಥಿತಿ ಇಜ್ ಮತ್ತು `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` ಮತ್ತು `hio_queue::Oneshot` ಆಧಾರಿತ `RemoteJoinHandle`.
- `src/sharded/`: `Sharded<T>` ಸಮಮಿತ ಖಂಡೀಕರಣ ಸಾಮಗ್ರಿ; ಪ್ರತಿ ಖಂಡದ ಇನ್‌ಬಾಕ್ಸ್, ವೇಕ್ ಸ್ಲಾಟ್, ಪ್ರಾರಂಭಿಕ ಹ್ಯಾಂಡ್‌ಶೇಕ್, ನಿಲ್ಲಿಸುವ ಸಂಕೇತ ಮತ್ತು ಕಾರ್ಯ ತಂತುಗಳ ಜೀವನಚಕ್ರವನ್ನು ಒಳಗೊಂಡಿದೆ; ಕಾರ್ಯ ತಂತುಗಳ ಸ್ಟ್ಯಾಕ್ ಕೆಳಮಿತಿ ರನ್‌ಟೈಮ್‌ನಂತೆ ಇರುತ್ತದೆ.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ಮತ್ತು `SelectPolicy`.
- `examples/spawn_dispatch.rs`: ರಿಮೋಟ್‌ಗೆ `!Send` future ಚಾಲನೆ ಮತ್ತು ಕೋರ್-ವಾರು ಸಾಕೆಟ್ ವಿತರಣೆಯ ಸಂಪೂರ್ಣ ಡೆಮೋ.

## ಬಳಕೆ ಮತ್ತು ಇಂಟರ್‌ಫೇಸ್

ಕೆಳಗಿನ ಸಂಪೂರ್ಣ ಚಾಲನೀಯ ಉದಾಹರಣೆ `examples/spawn_dispatch.rs` ಗೆ ಸಂಬಂಧಿಸಿದೆ:

```rust
//! worker ಕೋರ್‌ಗಳ ಮೇಲೆ `!Send` future ಅನ್ನು ನಡೆಸಿ, mesh ಕೋರ್‌ಗಳ ನಡುವೆ ಸಾಕೆಟ್‌ಗಳನ್ನು ವಿತರಿಸಿ.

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

/// ದೂರದಿಂದ spawn ಆದ worker ಕೋರ್ ಅನ್ನು ಸ್ವೀಕರಿಸಿ.
const SPAWN_CORE: usize = 0;

/// dispatcher ಗೆ ನೀಡಿದ ಸಾಕೆಟ್ ಸಂಖ್ಯೆ.
const CONN_CNT: usize = 16;

/// dispatcher ಗುರಿ ಸಾಧಿಸುವ ಕೋರ್ ಸಂಖ್ಯೆ.
const CORE_CNT: usize = 3;

/// ring ಸಾಮರ್ಥ್ಯ: ವಿತರಿಸಿದ ಪ್ರತಿ ಸಾಕೆಟ್ ಅನ್ನು ಧರಿಸಬಹುದು, ಕ್ಯೂ ತುಂಬಿದ ಕಾರಣ rollback ಆಗುವುದಿಲ್ಲ.
const RING_CAP: usize = CONN_CNT;

/// ಪ್ರತಿ ಪರಿಭ್ರಮೆಯಲ್ಲಿ worker ಥ್ರೀಡ್ ನಿರ್ವಹಿಸುವ jobs ಮತ್ತು task ಬಜೆಟ್.
const BUDGET: usize = 32;

/// ರೇಖೀಯ ಸಾಕೆಟ್ ಅನ್ನು ಸಿಮ್ಯುಲೇಟ್: `Copy` ಅಲ್ಲ, ಆದ್ದರಿಂದ ವಿತರಿಸುವಾಗ ನಿಜವಾದ descriptor ಹಾಗೆಯೇ move ಆಗುತ್ತದೆ.
struct MockUnboundSock {
  /// file descriptor ಬದಲಿಗೆ ಒಂದೇ identifier.
  fd_id: usize,
}

/// ಸಾಕೆಟ್ identifier ದಿಂದ ಪಡೆದ ನಿರ್ಣಯಕ peer address.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// ಅಸೀಮಿತ channel ಆಧಾರಿತ wake handle.
///
/// ಸ್ಲೀಪ್ ಮರು-ಪರಿಶೀಲನೆ ಮತ್ತು suspend ನಡುವೆ ಕಳುಹಿಸಿದ wake ಕ್ಯೂದಲ್ಲಿ ಉಳಿಯುತ್ತದೆ, ಆದ್ದರಿಂದ
/// worker ಥ್ರೀಡ್ ಈಗಾಗಲೇ ಆದ notification ನಲ್ಲಿ block ಆಗುವುದಿಲ್ಲ.
#[derive(Clone)]
struct ParkWake {
  /// suspend ಆದ worker ಥ್ರೀಡ್ ಅನ್ನು ಜಾಗರೂಕಗೊಳಿಸಿ.
  tx: Sender<()>,
}

impl ParkWake {
  /// worker ಥ್ರೀಡ್ ಹಿಡಿಯುವ receiver ಮತ್ತು ಅದರ handle ಅನ್ನು ಸೃಷ್ಟಿಸಿ.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// ಎಂದಿಗೂ suspend ಆಗದ ಕೋರಿಗೆ handle ಸೃಷ್ಟಿಸಿ.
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

/// ಕಾಯುತ್ತಿರುವ ಥ್ರೀಡ್‌ಗಳ suspend ಅನ್ನು ಬಿಡುಗಡೆ ಮಾಡುವ local task waker.
struct ThreadWake {
  /// `block_on` ನಲ್ಲಿ block ಆದ ಥ್ರೀಡ್.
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

/// ಕರೆಯುವ ಥ್ರೀಡ್ ಮೇಲೆ `fut` ಅನ್ನು ಮುಗಿಯುವವರೆಗೆ drive ಮಾಡಿ.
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

/// ಒಂದು ಕೋರಿಗೆ spawn ಆದ jobs ಮತ್ತು local tasks ಅನ್ನು `stop` set ಆಗುವವರೆಗೆ drain ಮಾಡಿ.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ಮೊದಲು ಕ್ಯೂವಾದ jobs ಅನ್ನು ನಡೆಸಿ, ನಂತರ sleep gate ನ full barrier ಅಡಿಯಲ್ಲಿ
    // inbox ಮತ್ತು local queue ಅನ್ನು ಮರುಪರಿಶೀಲಿಸಿ, ನಂತರವೇ suspend ಮಾಡಲು ಅನುಮತಿಸಲಾಗುತ್ತದೆ.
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

/// `SPAWN_CORE` ಮೇಲೆ `!Send` future ಅನ್ನು ನಡೆಸಿ ಫಲಿತಾಂಶವನ್ನು ಕಾಯಿ.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  // ಒಳಪದರದ ಫಲಿತಾಂಶ ವರದಿಯು ಸರದಿಗೆ ಸೇರಿಸಲಾದ ಕಾರ್ಯಗಳ ವೇಕ್ ಫಲಿತಾಂಶವನ್ನು ಒಳಗೊಂಡಿದೆ; ವೇಕ್ ಅನ್ನು ಮರುಪ್ರಯತ್ನಿಸಬೇಕಾದರೂ ಹ್ಯಾಂಡಲ್ ಇನ್ನೂ ಮಾನ್ಯವಾಗಿದ್ದೇ ಇರುತ್ತದೆ.
  let (handle, wake): (RemoteJoinHandle<u32>, _) =
    client.spawn_on(SPAWN_CORE, async move || {
      // ಎರಡು `Rc<Cell>` local variables ಈ future ಅನ್ನು `!Send` ಆಗಿಸುತ್ತವೆ; ಎರಡೂ
      // worker ಕೋರಿನಲ್ಲಿ ಮಾತ್ರ ಸೃಷ್ಟಿಸಿ ಬಳಸಲಾಗುತ್ತದೆ, ಕರೆಯುವ ಥ್ರೀಡ್‌ನಲ್ಲಿ ಎಂದಿಗೂ ಅಲ್ಲ.
      let base = Rc::new(Cell::new(1u32));
      let step = Rc::new(Cell::new(41u32));
      assert_ne!(thread::current().id(), caller);
      base.set(base.get() + step.get());
      base.get()
    })?;
  wake?;
  assert_eq!(block_on(handle), Ok(42));

  // suspend ಆದ worker ಥ್ರೀಡ್ ಅನ್ನು ಬಿಡುಗಡೆ ಮಾಡಿ, ಅದರ loop stop flag ಅನ್ನು ಗಮನಿಸಬೇಕು.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// ದ್ವಿ-ಯಾದೃಚ್ಛಿಕ ಆಯ್ಕೆಯಿಂದ ಸಿಮ್ಯುಲೇಟೆಡ್ ಸಾಕೆಟ್‌ಗಳನ್ನು ವಿತರಿಸಿ, ಲೋಡ್ ಬಿಡುಗಡೆಯನ್ನು ಪರೀಕ್ಷಿಸಿ.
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

  // ಕೋರ್ 0 acceptor ಆಗಿ ಕಾರ್ಯನಿರ್ವಹಿಸುತ್ತದೆ: ಪ್ರತಿ ಸಾಕೆಟ್ ದ್ವಿ-ಯಾದೃಚ್ಛಿಕ
  // ಸ್ಟ್ರ್ಯಾಟೆಜಿ ಆಯ್ಕೆ ಮಾಡಿ, ಗುರಿ ಕೋರಿನ ದಿಕ್ಕುಬದ್ಧ ring ಮೂಲಕ move ಆಗುತ್ತದೆ.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // ಪ್ರತಿ ಪೋರ್ಟ್ ತನ್ನ ಕೋರಿಗೆ ಬಂದ ಸಾಕೆಟ್‌ಗಳನ್ನು drain ಮಾಡುತ್ತದೆ.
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

  // adopt ಮಾಡಿದ ಸಾಕೆಟ್‌ಗಳನ್ನು ಹಾಕುಹೋಕಿಸಿ ಎಲ್ಲಾ guard ಗಳನ್ನು ಬಿಡುಗಡೆ ಮಾಡಿ, ಲೋಡ್ table ಅನ್ನು ಶೂನ್ಯಕ್ಕೆ ಕೊಂಡುಹೋಗಿ.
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

## ವಿನ್ಯಾಸ ಹಿನ್ನೆಲೆ

ಕ್ರಾಸ್-ಕೋರ್ ಸಂವಹನಕ್ಕೆ ಎರಡು ಸಾಮಾನ್ಯ ವಿಧಾನಗಳಿವೆ: ಒಂದು ಗ್ಲೋಬಲ್ ಕ್ಯೂ ಅನ್ನು ಹಂಚಿಕೊಳ್ಳುವುದು, ಅಥವಾ ಪ್ರತಿ ಕೋರ್ ಜೋಡಿಗಿವೆ ಒಂದು ಸ್ವತಂತ್ರ ಚಾನೆಲ್ ಸೃಷ್ಟಿಸುವುದು. ಹಂಚಿಕೊಂಡ ಕ್ಯೂಗೆ ಗ್ಲೋಬಲ್ ಸಿಂಕ್ರೋನೈಸೇಶನ್ ಅಗತ್ಯ, ಕೋರ್‌ಗಳು ಹೆಚ್ಚಾದಷ್ಟು contest ಹೆಚ್ಚುತ್ತದೆ; ಸ್ವತಂತ್ರ ಚಾನೆಲ್‌ಗಳು contest ಅನ್ನು ಒಂದು ಕೋರ್ ಜೋಡಿಗೆ ಮಾತ್ರ ಅಂಚುಮಾಡುತ್ತವೆ, ಆದರೆ `core_cnt²` ring ಗಳ slot ಮೆಮೋರಿ ನಿಜವಾದ ಸಂವಹನ ಪ್ರಮಾಣಕ್ಕಿಂತ ಹೆಚ್ಚಾಗಿರಬಹುದು. `hio_mesh` ಸ್ವತಂತ್ರ ಚಾನೆಲ್‌ನ ಲಾಕ್-ಫ್ರೀ ಗುಣವನ್ನು ಕಾಯ್ದಿರಿಸಿ, slot ಹಂಚಿಕೆಯನ್ನು ಮೊದಲ ಬರಹಕ್ಕೆ ಮುಂದೂಡುತ್ತದೆ: ಖಾಯಂ ವೆಚ್ಚ ಕೇವಲ `core_cnt²` ring ತಲೆಗಳು ಮತ್ತು `core_cnt` wake gate ಗಳಷ್ಟು, ನಿಜವಾದ ವೆಚ್ಚ ಸಕ್ರಿಯ directional ಜೋಡಿಗಳೊಂದಿಗೆ ಏರುತ್ತದೆ. ಅಸಕ್ತ ಕೋರ್ ಜೋಡಿಗಳು slot ಗಳನ್ನು ಹಂಚಿಕೊಳ್ಳುವುದೂ ಇಲ್ಲ, cache line contest ಸೃಷ್ಟಿಸುವುದೂ ಇಲ್ಲ.

Sleep-edge ವಿನ್ಯಾಸ ಎರಡೂ ಬದಿಗಳ ವೆಚ್ಚ ಅಸಮಮಿತಿಗೆ ವಿಶೇಷವಾಗಿದೆ. ಉತ್ಪಾದಕ ಪ್ರತಿ ಸಂದೇಶಕ್ಕೆ ಒಂದೇ ಒಂದು `light_barrier` ಮತ್ತು ಒಂದು ಸ್ಥಿತಿ ಓದು ಮಾಡುತ್ತದೆ, `CORE_RUNNING` ಅಥವಾ `CORE_NOTIFIED` ಗುರಿಗಳು system call ಗಳನ್ನು ಪ್ರೇರಣೆ ಮಾಡುವುದಿಲ್ಲ; ಸೇವಕ ಪ್ರತಿ suspend ಕ್ಕೆ ಒಂದೇ ಒಂದು `heavy_barrier` ಮಾಡುತ್ತದೆ, ಮತ್ತು sleep ಸ್ಥಿತಿಗೆ ಪ್ರವೇಶಿಸಿದ ನಂತರದ queue ಮರುಪರಿಶೀಲನೆಯಿಂದ missed wake window ಅನ್ನು ಮುಚ್ಚುತ್ತದೆ. `CORE_SLEEPING` ನಿಂದ `CORE_PENDING` ಗೆ claim ಮಾಡುವ ಉತ್ಪಾದಕರ ಮಾತ್ರ backend wake ಅನ್ನು ಕರೆಯುತ್ತಾರೆ, backend ಸ್ವೀಕರಿಸಿದ ನಂತರವೇ `CORE_NOTIFIED` ಪ್ರಕಟಿಸಲಾಗುತ್ತದೆ; ವಿಫಲವಾದರೆ `CORE_SLEEPING` ಗೆ ಹಿಂತಿರುಗಿಸಲಾಗುತ್ತದೆ, ಮುಂದಿನ ಉತ್ಪಾದಕರ notification ಈ wake ಅನ್ನು ಮತ್ತೆ ಆರಂಭಿಸುತ್ತದೆ. `CORE_PENDING` ಇನ್-ಫ್ಲೈಟ್ claim ಗೆ ಸಿಕ್ಕ ಉತ್ಪಾದಕರು ಅದು ಮುಗಿಯುವವರೆಗೆ ಕಾಯುತ್ತಾರೆ, ಆದ್ದರಿಂದ "claim ಆದ ಆದರೆ ಎಂದಿಗೂ ಡೆಲಿವರ್ ಆಗಿಲ್ಲ" ಎಂಬ ಇಜ್ ಅನ್ನು "notified" ಎಂದು ಪರಿಗಣಿಸುವ ಸ್ಥಿತಿ ಬರುವುದಿಲ್ಲ. Gate ಗಳು ಕೋರ್ ಪ್ರತಿಯೊಂದಕ್ಕೆ ಸ್ವತಂತ್ರ cache line ಗಳನ್ನು ತುಂಬುತ್ತವೆ, ಒಂದು ಉತ್ಪಾದಕನ notification ಪಕ್ಕದ ಕೋರ್‌ಗಳ ಸ್ಲೀಪ್ ಸ್ಥಿತಿಯನ್ನು invalidate ಮಾಡುವುದಿಲ್ಲ.

ಸಾಕೆಟ್ ಪ್ಲೇಸ್ಮೆಂಟ್ ಎರಡು-ಆಯ್ಕೆ ರೆಂಡಮ್ ಸೆಲೆಕ್ಷನ್ ಅನ್ನು ಬಳಸುತ್ತದೆ: ಪ್ರತಿ ಬಾರಿ ಎರಡು ಕೋರ್‌ಗಳ ರಿಲಾಕ್ಸ್ಡ್ ಕೌಂಟ್‌ಗಳನ್ನು ಮಾತ್ರ ಓದು ಮತ್ತು ಸ್ವಲ್ಪವಾದವನ್ನು ಆಯ್ಕೆ ಮಾಡಲಾಗುತ್ತದೆ, ಗ್ಲೋಬಲ್ ಲಾಕ್ ಅಗತ್ಯವಿಲ್ಲ, ಎಲ್ಲಾ ಕೋರ್‌ಗಳ ಆಟಮಿಕ್ ಸ್ನ್ಯಾಪ್‌ಶಾಟ್ ಅಗತ್ಯವೂ ಇಲ್ಲ. `CoreLoadTable` ನ ಕೌಂಟರ್‌ಗಳು ಪ್ರತಿಯೂ ಸ್ವತಂತ್ರ, ಸೆಲೆಕ್ಷನ್ ಫಲಿತಾಂಶ ಪ್ಲೇಸ್ಮೆಂಟ್ ಹಿಂಟ್ ಮಾತ್ರ, ಸಿಂಕ್ರೊನೈಸೇಶನ್ ಪಾಯಿಂಟ್ ಅಲ್ಲ; ನಿಜವಾದ ಸರಿಯತೆ `OwnedConnGuard` ನಿಂದ ಖಚಿತಪಡಿಸಲ್ಪಡುತ್ತದೆ, ರಿಂಗ್ ತುಂಬಿದಾಗ, ರದ್ದುಮಾಡಿದಾಗ ಮತ್ತು ಮುಚ್ಚಿದಾಗ ಇನ್‌ವೆಲ್ಯಾಪ್ ಡಿಸ್ಟ್ರಕ್ಷನ್‌ನಲ್ಲಿ ಖಚಿತವಾಗಿ ಒಮ್ಮೆ ಆಕ್ರಮಣ ರೋಲ್‌ಬ್ಯಾಕ್ ಆಗುತ್ತದೆ. ಸೆಲೆಕ್ಟರ್ ಸ್ಥಿತಿ ಪೋರ್ಟ್ ಜೊತೆಗೆ ಆ ಕೋರ್‌ನಲ್ಲಿ ಉಳಿಯುತ್ತದೆ, `PowerOfTwo` ಮತ್ತು `RoundRobin` ಸ್ಥಿರ ಸಮಯ, `LeastLoaded` ರೇಖೀಯ ಸ್ಕ್ಯಾನ್.
