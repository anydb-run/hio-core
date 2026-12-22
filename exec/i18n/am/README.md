# hio_exec

የ hio ማንዩ-ኩሪ መጠመቂያ ኩርነል። የኦፕሬቲንግ ሲስተም ቲጦር አንድን ዳሳኛ ፋኩን በቀላሉ ይበቃል፤ ተግባሮች፣ ዝግጁ ሰንሰለቶች፣ የጊዜ ሳጋ እና የመግደብ ሱጥ ሁሉም በዚያ ቲጦር ወንድ ይሆናሉ፤ የመጠመቂያ ሙሉ ጊዜ መስመር ምንም መጻረጫ አይጨምርም፣ አቶሚክ መመሪያዎችም አይላክም።

ለላይኛው ግንኙነት ሶስት ነገሮችን ይሰጣል፤ ተልእኮ ፍጠራ እና ድሣሽ፣ በሙሉ-ጊዜ መሠረት ተልእኮ ድሣሽ፣ የታገለ ጥላያን ኮር ውጭ ቤት-ጊዜዎች ወደ ጋራ። የተጠናቀቀ ማዕበል ከተጠሪው ማሻጋሪ በመግባት ይመጣል፣ ስለዚህ አንዱ ኬርነል በእውነተኛ መዋቅር ማሻጋሪ ላይ ሆነ ይሰራል፣ በሙሉ-ጠፊታ ገምተኛ ሙከራ ለጋሪ ግንኙነት ላይም።

## ፍጥነት ፍተና

${ ./bench.md }

## ቁልፍ ባህሪያት

- የተዘዋወረ ወረፋ-ቁጥር፤ 56 ባይት ተልእኮ-ራዕስ በባለ-ሀቅ ቤት-ጊዜ ላይ ስለ-ቁጥር ይጠቀማል፤ ኮር-ለ-ኮር የተቀየረ ድሣሽ ብቻ ርቀት-ቁጥር ይጠቀማል፤ ተፈጥሯዊ ድሣሽ፣ ቅጂ እና ማስወገድ ሁሉም ስለ-ቁጥር ማንበስ-መጻፍር ናቸው።
- የጥቅል ተግባር ቁርጥ፦ 128 እስከ 2048 ባይት ያሉ አምስት ደረጃ ወጥቶች በ16 ባይት ማጠጋጋት ከ16 KiB ጥቅል ይቆራሉ፣ በእያንዳንዱ ኩሪ ነፃ ቁርጦችን የሚያከማች ካሽ አለ፤ ማደሻና ማጠናቂያ ሙሉ ጊዜ መስመር አቶሚክ መመሪያ አይላክም፣ አድራሻው የተግባር ዕድሜ ሁሉም አይቀይርም፤ ሙሉ ጥቅል ቁርጦች ተመልሰው ከዋለ ጥቅሉ በቀጥታ ወደ ጠቅላላ አከማችቻ ይመልሳል፣ አንድ 1 Hz ግፊት ጊዜ ገና አልተጠቀመላቸውም የሆነ ወጥት ካሽ ቁርጦችን ወደ ጥቅል ይመልሳል፣ ባዶ ኩሪዎች ስለዚህ ጤረ ጊዜ ማረኛ አያይዙም። ከ16 ባይት ይበልጥ ማጠጋጋት የሚፈልጉ ፊዩቸሮች ወደ ነፃ ሺፕ አከማቻ ይመለሳሉ።
- ዜሮ-አቶሚክ ሥነ-ጥበብ ማስታራት፦ `block_on` ሥነ-ጥበብ ፊዩቸር ማስታራቻ ማሳሰቢያ ስርዓት ሲቆጣጠሪ እና ማስታራት ቅጂ በባለቤቱ ቲጦር ምቹ ክፍል ውስጥ ይቆያሉ፣ አገልጋይ ማስታራት፣ መብታት፣ ማፍታት አቶሚክ መመሪያ አይላክም፤ ወደ ሌላ ቲጦር የተባታተመ ማስታራቻ ብቻ ወደ ጠንካራ ማሳሰቢያ ይሰፋል እና በአቶሚክ ሜዳ ይጨነቃል። ኩሪ-ዲኩሪ ማስታራት በሌላ መጻረጫ የለሽ ሁቆን-ቁርጥ ይላካል፣ ለእያንዳንዱ ማስታራት መጻረጫ አይጨምርም፤ መጥፋት ሲጠየቅ በመጀመሪያ በጉዞ ያሉ ኩሪ-ዲኩሪ ምልክቶች ይጠብቃል፣ ከዚያ ያሉ አገልጋይ ማሳሰቢያዎች ወደ ጠንካራ ማሳሰቢያ ስርዓት ሲቆጣጠሪ ይቀየራሉ፣ ቀድሞ የደረሰ ማስታራቻ በመጨረሻ ማፍቻ ቲጦር ይሰበሰባል።
- አንድ-ጊዜ መግቢያ ሞገድ፦ መጠመቂያው በእያንዳንዱ ዙር አንድ ጊዜ ሁኔታ-መግቢያ ያደራል፤ ማስታራት ትኬቶች፣ ጊዜ ማፋጫ እና ተግባር መነቃቂያ በተመሳሳይ መግቢያ ሁኔታ ይጋራሉ፤ የሰሞተር የሌለበት ዙር በ64 ዙር ግፊት ርቂት የጊዜ ማሰባሰብ ይሰራል፣ ባዶ ወይም ፈጸማ አገልጋይ ሞገድ በእያንዳንዱ ዙር ሰሞተርን አይሞክርም።
- በርቀት-ማስታራት የሚመራ ይላከት ማደቅፍት፦ ትኬቶች በእውነት ኩሪ-ዲኩሪ ተመልሰው ካሉ ወይም ሥነ-ጥበብ ፊዩቸር በርቀት ማስታራት ከተመለከተ ከኛ፣ ማቆያ-ቅጥያ ገደብ ወደ `SHORT_SPIN_CNT` ይመለሳል፤ እያንዳንዱ ማደቅፍት ሥራ አልገኘም ከሆነ ወደ ግማሽ ይቆራል። ፈጸማ ማንዩ-ኩሪ I/O ሞገድ ስለዚህ ኩሪ-ሞከር በፊት ዜሮ ማደቅፍት ያደራል፣ በርቀት አምራች በጠብታ ጊዜ በቀጥላ ያለውን ቀጣይ ማስታራት ይይዛል።
- ተግባሮች ማሳሰቢያ አያይዙ፦ በኩሪ ሁኔታ የተፈጠሩ ተግባሮች ሁኔታ ቁጥር፣ እንቦክስ አድራሻ እና ወገን ቁጥር ብቻ ያመዘግባሉ፣ ማደሻና ማፍታት እያንዳንዱ ትርፍ ማሳሰቢያ ስርዓት ሲቆጣጠሪ ይቀንሳሉ፤ ኩሪ-ዲኩሪ ትኬቶች በቀጥታ በዚያ እንቦክስ ይደርሳሉ፣ ጠቅላላ መዝገብ ማግለብ አያስፈልግም። እንቦክስ በወገን ይደጋፋል፣ የተጠፉ ትኬቶች ወደ ላኪ ገብተኛ ይመለሳሉ፣ ስለዚህ ቀድሞ የደረሰ ማስታራቻ ወደ አዲስ ሁኔታ ሊጻፍ አይችልም።
- ዜሮ-ማስፈጠር ዝግጁ ሥርጭት፤ 2 KB ቋሚ ማድረብ በመጀመሪያ-ደረጃ ካሽ ውስጥ በቋሚ ይኖራል፣ ከዚያም የቅርብ-ድሣሽ ጫላ አንድ እና ተልእኮ-ራዕስ መስኮችን የሚጠቀም የገባ-አረፋ ሥርጭት አንድ፤ ጠልቅ ባጠፋ ሥርጭቱ ወደ ቋሚ መጠን ይመለሳል።
- ቋሚ-ጊዜ ሰዓታዊ፦ አራት-ደረጃዊ 64-ማዕከያ ባይትማፕ ጊዜ-ጭንዳ ጠቅታ 4 KB ይይዛል፤ ቀጣይ ማጠናቀቅ በባይትማፕ ማደወርና ተዛማቲ ዜሮ ቁጠሮ በአንድ ዕድሚ ይሰላል፤ ባዶ ማዕከያዎች ሁሉ ይዛመዳሉ፤ ነጠላ `TimerSlot` በዋጋ ላይ ዳግም-ማስቀመጥና ማስታገስ ይደግፋል። `with_tick_ns` ስኬት ወደ 250 µs ወይም 500 µs ለመቀየር ይችላል፤ አራት-ደረጃዊ 64-ማዕከያ አቀማመጥና 4 KB መጠን አይቀየር፤ ሙሉ-ጭንዳ ጊዜ ከስኬት ጋር ይቀንሳል፤ ከስኬት-ታች ማጠናቀቅ በትክክለኛ ናኖ-ሰከንድ ፈጣን-መንገድ ይሄዳል፤ ካልተጠበቀ ላይቅ-ሰንጠቄ አይንቀሳቀስ፤ በደረጃ መጋጨት ሲሆን ሙሉ የተጠበቀ ላይቅ-ሰንጠቄ በቡድን ዳግም ይስተካል፤ በአንድ ማዕከያ ውስጥ FIFO ይቆያል። በቡድን ማስታገስ ከአሁን-ትንሹ ዋጋ ሲወጣ አንድ-ጊዜ ብቻ ይሰላል፣ ለአንድ-አንድ ማጠቃለል ለማስወገጃት።
- ሁነ-ጊዜ-ያልተጠበቀ የግቤ-ሰዓትና ከማብራት በኋላ ጥቅል፦ `now_ns` / `now_ms` በእያንዳንዱ ዕድሚ የአኪሪ-ሰሪ ቀዋሚ-ሰዓት ይነቃል፤ `wall_clock_us` / `wall_clock_ms` በሁነ-ጊዜ-ያልተጠበቀ ግምት ከፍተኛ-ደረጃ `clock_gettime` ወይ-አደረጃን ያስወግዳሉ፤ `register_wake_hook` የመገጣጠም ፓውል ወይም ሁነ-ሁኔታ-ሜኬኒዝም በዘመን መደብ በውስጥ-ሥርዓት ማብራት ሲመለስ ከፍተኛ-ወጪ ያልሆነ ይተርስ-ጊዜ ሲተርስ ለመቅረብ ይቻላል።
- በክፍል ዋጋ ስርዓት፦ ረቂቅ ስርዓት-ቡድን በትንሹ ማቀነየት ባዶ-ሥራ-ጊዜ መሠረት ይመረጣል፤ ዋጋ-ፍላጎት ተለቀቅጠቅ በፊት የተገኙ ግድ-ሥር-ተገላቢያ ይጠቀማሉ፣ አንድ ማባዛት-ማድመጥና አንድ ወደ-ጥቅላት ማጓጓዝ ብቻ ይበገላል፣ ፊጥ-ማከፋፈል አይደረግም፤ እያንዳንዱ መጠየቅ በግቤ-ሰዓት ልዩነት ይቆጠራል፣ ከአንድ-ጊዜ ዋጋ በሥራተኛ ጭቆማ ደረጃ ይገደባል፣ ሜዳ-ስፋት በኦፕ-ሲስቴም ሲፍጠር ያ ጊዜ ክፍተት-ቡድን ውስጥ አይቆጠርም፤ poll ውስጥ ትክክለኛ መደበቅ ሁለት-ጭቆማ ብቻ ይቆጠራል፣ ምክንያቱም ሙሉ ሜዳ በአንጻር ይይዛል፣ የመደበቅ ሥራዎች ክፍተት-ፓውል ውስጥ መሄድ ይገባቸዋል፤ ረቂቅ-ቡድን ዘላለም አልተጠቀመም ያለ ሜዳ ክፍት-ዳግም-ጀምር ሙሉ በሙሉ ይዛመዳል።
- ባዶ ማረኛ መመልሻ፦ 1 Hz መመልሻ ሁቆን ሞገዱን ይከተላል፣ ቁርጥ ሠሌዳ፣ ቡፋር ሱጥ ወይም አሳልጣ በዚህ ነፃ የሂደት ማረኛ ሊመልሱ ይችላሉ፣ ነፃ የጊዜ-ቁጥጥር ተግባር አያስፈልግም፤ ሁቆን በወገን-ባዶ ዝርዝር ቁርጥ ሠሌዳ ውስጥ ይቆያል፣ መሰረዝና መገኘት ሁለቱም ቋሚ ጊዜ ይታላሉ፣ ግፊት ግማሽ-ምስል ተመሳሳይ ቡፋር ይጠቀማል፣ ጥበቃ ጊዜ አከማቻ አይጨምርም፤ የተግባር ቁርጥ ሠሌዳ ባዶ ወጥቶች እንዲሁ በዚህ ግፊት ይገናኛሉ፣ ካሽ ቁርጦች ብቻ ሲኖሩ ቀጣይ መመልሻ ጊዜ ወደ ማቆያ-ግደብ ይጨምራል።
- ርቂት-ማብቃት የመግደብ ሱጥ፦ የመጀመሪያው የመግደብ ተግባር ከዋለ የሥራ ቲጦር ይፈጥራል፣ ባዶ ጊዜ-ግደብ ከተቆራ በኋላ ቲጦሩ በራሱ ይውጣል፣ የመግደብ አቅም ያልተጠቀሙበት ኩሪዎች ቲጦር አይተርፉም፤ ውጤቶች በሌላ መጻረጫ የለሹ አንድ-እሴት መስክ ይመለሳሉ፣ ጠብቃ በማደቅፍት ጊዜ መጻረጫ አይጨምርም፣ መቋረጥና ሱጥ መዝጋት ግልጽ ስህተት ይሁኑ።
- ቅድመ-ተከታታይ ማቋረጥ፤ ማስፈጽሚያ መጀመሪያ የመሠረት ድሣሽ ይዘጋል፣ ከዚያም ሠርገኛ ተልእኮችን ይሰርዝ፣ ጊዜ-ጀልባን ያቅጥብ፣ የሥራ ቤት-ጊዜዎችን ያገባራል፣ ጨረሱም ማሻጋሪን ይፈቃል፣ ዘፈቀረ ድሣሽ የተዘጋውን ምልክት ብቻ ነው የሚደርሰው።
- `no_std` + `alloc` ሁለት-መስመር፦ በዘፈቃደ `std` ባህሪ ስርዓት ጊዜ-ጠቋሚ፣ የመግደብ ቲጦር ሱጥ እና የመደብር ቤተ-ሙከራ ስህተት ለውጥ ይሰጣል፤ የዘፈቃደ ባህሪዎች ሲጠፋ፣ መጠመቂያ ኩርነል፣ የጊዜ ሳጋ እና ትኬት እንቦክስ በሙሉ ይጽናሉ፣ ቦታዊ ሁኔታ በተገባረ ቁርጥ መገናኛ ይቆጠባል፣ ጥገና-መካከኛ ፕላትፎርሞች `register_bare_tls_hook` በመጠቀም "አሁን ኩሪ ቁጥር + በኩሪ ቁርጥ አድራሻ" ተመለስ-ጊዜ ሊመዘግቡ ይችላሉ፣ ሲመዘገቡ ከሆነ ወደ ኩሪ 0 ባህርያዊ ጥበቃ ቁርጥ ይመለሳሉ።

## የፋይል አወቃቀር

- `src/lib.rs`፦ በጋራ-ደረጃ ማጣቀስና ነጻ-ውጤት ምርጫ-ማስተላለፊያ።
- `src/task/`፦ ሥራ-ምዝግብ፣ ምቹ-ግምገማ-ቁጥር፣ ሁነ-ሁኔታ-ሜኬኒዝምና ክፉ-ሥራ-ቤገጽ።
- `src/slab.rs`፦ በእያንዳንዱ ሜዳ መጠን-ወገን ሥራ-ማዕከያ ዘወትር፣ 16 KiB ገጽ-ቁርጥና ገጽ-ደረጃ መመለስ።
- `src/tls.rs`፦ ሜዳ-ቦታ-ሁኔታ አንድ-ማዕከያ፣ ወኪል-ስፋት ክፍተት-ቤገጽና ክፉ-ሜኦ ክፍተት-ቤገጽ ተከላ-ግብ።
- `src/cold_mutex.rs`፦ ቀዝቃዛ-መንገድ ብር-አር፦ ወኪል `Mutex` ወይም ክፉ-ሜኦ አንድ-ሣም-ባይት ማቆም-ቁል።
- `src/portable.rs`፦ ሰውነት-ማጠቃለል፣ ግምገማ-ቁጥር ልሽ-መቀዘትና ክፍተት-መመለስ።
- `src/waker.rs`፦ ሁለት-መንገድ ማብራት-ፊደል፣ ብኒት-ማብራት-አቅርብና ሜዳ-መካከል ጥቅስ-ፓውስቶሪ።
- `src/queue/`፦ ዝግጁ-ሴራ፣ ልሽ-ላይቅ-ሰንጠቄ፣ ሥራተኛ-መጠንና ሜዳ-ኳንተክስት።
- `src/sched/`፦ የጊዜ ቁርጥራጭ ተባባሪነት ቀዳሚነት መውሰድ እና በክብደት የሚመደብ ፍትሃዊ ተራ (`SchedGroup`፣ `maybe_yield`፣ `need_preempt`)።
- `src/timer/`፦ የጊዜ ዑደት፣ የመተኛት እና የጊዜ ማብቂያ ፕሪሚቲቮች፣ ወቅታዊ ጊዜ መቆጣጠር፣ በቦታው ሊገጠም የሚችል `TimerSlot`፣ 1 Hz የመልሶ ማግኛ ማንሳት (`ReclaimSlot`) እና ከእንቅልፍ ከተነቃ በኋላ የሚሰራ ማንሳት።
- `src/blocking.rs`፦ በፍላጎት ፈጠር፣ ከክፍት ጊዜ ለመውጣት የመደበቅ ስፋት-ፓውል (በ `std` ብቻ)።
- `src/blocking_job.rs`፦ የታገዱ ተግባራትን የሚያስወግድ አሃድ፣ የውጤት ቀላል ቦታ እና `BlockingHandle` (`std` ብቻ)።
- `src/stack.rs`፦ የሥራ ተራራ መሠረት መስመር ስሌት (`worker_stack_byte`፣ `std` ብቻ)።
- `src/exec/`፦ አኪሪ-ሰሪ ሥር-ጊዜ፣ የሥር-ሰዓትና መዝጊያ-ደረጃ።
- `src/step.rs`፦ ለአስተናጋጅ የክወና ዑደት የተዘጋጀ፣ ሳይታገድ በአንድ እርምጃ የሚያስተላልፍ ድልድይ (`Executor::poll_step`፣ `StepOutcome`)።
- `src/fast_wake.rs`፦ ሦስት-ሁኔታዊ ኮር እንቅልፍን በዳርቻ የሚቆጣጠር `CoreState` እና ዜሮ አቶሚክ ቀጥተኛ ማንቂያ ሃንድል `TaskWakeRef`።
- `src/ui_wake.rs`፦ በተራድ መካከል ዳርቻዎችን የሚዋሃድ የአስተናጋጅ UI ማንቂያ ድልድይ `UiWakeBridge`።
- `src/join.rs`፦ ሥራ-መገጣጠም ቤገጽና ውጤት ማጭበርበር።
- `src/comb.rs`፦ ነገ-ክፍጣት `join`፣ `try_join`፣ `select` ዘገይ `Either`።
- `src/error.rs`፦ ሥራ-አልተሳለ-ምክንያት።
- `examples/exec_loop.rs`፦ ሙሉ-ማሳያ፦ ሥራ-ማፍጠር፣ ክፍተት-መስጠት፣ ሰዓታዊ፣ መደበቅና መዝጊያ ጊዜ ጽዳት።

## መጠቀም እና ኢንተርፊስ

```rust
//! በረጋ-ግድ ሞክ ድሆ-አኳን ዙሪያ አንድ `Executor` መግፋት፦ ተግባር ማደሻ፣
//! ተግባር-ጋራ ማስወጣ፣ sleep፣ interval እና timeout መጠበቅ፣ አንድ
//! የመግደብ ጅምላ ማስገባት፣ 1 Hz መመልሻ ሁቆን ማገጣጠም፣ እና አክሲጄተር ሲፈሰስ
//! ኋላ-ተግባር መቋረጥ ማሳየት።

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// ደረሱት የመመልሻ ግፊቶችን ያቆጥር።
struct TickHook {
  /// ደረሱት የግፊት ቁጥር።
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// አባቂውን ፊዩቸር ሲጥፋ አንድ ምልክት ይጭፍ።
struct DropProbe {
  /// ከዋና ቲጦር የሚጋራ ምልክት።
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// ማሳያ ለመሸፋፊያ ዋጋ።
struct Summary {
  /// የተጠለመ ተግባር ውጤት፣ በ `JoinResultExt` ይነባል።
  joined: u32,
  /// በነፃ መግቢያ የተጠለመ ተግባር ውጤት።
  nested: u32,
  /// የተገኘ የመግደብ ጅምላ ውጤት።
  offloaded: u32,
  /// ሥነ-ጥበብ ፊዩቸር ወቅር ጊዜ ውስጥ ደረሱት የመመልሻ ግፊቶች ቁጥር።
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
    // የተጠለመ ተግባር ዋጋውን ከመፍጠር በፊት ሦስት ጊዜ ይጨፍጋል።
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // ነፃ መግቢያ ወደ ይህ ቲጦር ውስጥ የገባውን ሁኔታ ያመላጭ።
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // የመግደብ ጅምላ ከፋኩ ውጭ ይሠራል፣ እና በሞገድ ውጤቱን ይመልሳል።
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // በእያንዳንዱ ዙር አንድ ግፊት፣ በተመሳሪው 4 KB የጊዜ ሳጋ ይሰጣል።
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // ውስጣዊ sleep ጊዜ-ግደብን ስለሚቀጥር፣ በፍጥነት ምዛኝ በመጀመሪያ ይቆራል።
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // ተቋረጮቹ ተግባሮች ዋጋውን ዘንብ አድርጎ መቋረጥ ይፈልጋሉ።
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // ሞክ ሰሞተር አንድ ክፍተትን ሲያልፋል፣ 1 Hz ሁቆን ይነቃል።
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // ኋላ-ተግባር እዚህ ይቆማል፤ አክሲጄተር ሲጥፋ ይቋረጣል።
    // ጥቁል በፊዩቸር ተይዟል፣ ስለዚህ አልተሸፈነም ተግባር ግን ይጥፋዋል።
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

ሙሉ ማሳያውን በ`examples/exec_loop.rs` ይመልከቱ፣ በገምተኛ ሙከራ ለጋሪ ግንኙነት ላይ ይሠራል።

## ኢንተርፊስ

### ማስፈጽሚያ

`Executor<D, C = SystemClock>` በ`std` ሥር በነባሪነት ከስርዓት ሰዓት ጋር ተያይዞ፣ የአንድ ኮር ዐውድን ከአንድ ዳራ ጋር ያዋህዳል፤ በራስ-ሰር ማሽን `not(feature = "std")` ሥር ስርዓት ሰዓት ስለሌለ፣ `Executor<D, C>` የሰዓት ዓይነቱን በግልጽ መስጠት አለበት። አንድ የጄኔሪክ እርከን ሁለቱንም የግንባታ ዓይነቶች በአንድ ጊዜ ይዞ፣ የዑደት እና የመዝጊያ ቅደም ተከተሉን አንድ ጊዜ ብቻ ይጽፋል።

- `new`፣ `with_tick_ns`፣ `with_driver_clock`፣ `with_clock`፣ `with_clock_and_tick_ns`፦ በቅደም ተከተል በስርዓት ሰዓት (በነባሪነት ወይም የተወሰነ የዑደት ልኬት)፣ በዳራው የራሱ ሰዓት ወይም በማንኛውም ሰዓት ይገነባሉ፤ `new` እና `with_tick_ns` በ`std` ሥር ብቻ ይገኛሉ።
- `driver`፣ `ctx`፣ `local_wake`፣ `enter`፣ `core_state`፦ ዳራውን፣ የኮር ዐውድን፣ የዑደት ማንቂያ ሃንድልን፣ ወደ ዐውድ መግባትን ወይም የዚያን ኮር `CoreState` የእንቅልፍ ዳርቻ መቆጣጠሪያን ያገኛሉ።
- `spawn`፣ `spawn_in`፣ `set_group_share`፣ `group_share`፦ በነባሪው ቡድን ወይም በተወሰነ `SchedGroup` ውስጥ ተግባራትን ይፈጥራሉ፣ እንዲሁም የመደበኛ ቡድንን ክፍለ ድርሻ ይወስኑ ወይም ያንብባሉ።
- `spawn_blocking`፣ `set_blocking_cfg`፦ የታገዱ ክሎዞችን ያቀርባሉ፣ እንዲሁም ፑሉ ከመፈጠሩ በፊት አወቃቀሩን ይወስናሉ፤ ሁለቱም በ`std` ሥር ብቻ ይገኛሉ።
- `set_poll_budget`፣ `poll_budget`፣ `set_backoff_from_profile`፦ የፖል ባጀትን ይጭኑ ወይም ያንብቡ፤ `PollBudget` በተባባሪ ተግባራት ባጀት እና በተጠቃሚ ሁነታ የሚከናወን የቁጥጥር ፖል ባጀት ይከፈላል፤ `from_mode` የ`PollMode::BusyPoll`ን ወደ `MAX_BUSY_POLL_US` (50 µs) ከማይበልጥ የራስን ማዞር መስክ ይለውጣል፣ ሌሎቹ የመጠበቂያ ስልቶች ደግሞ የቁስል ባጀቱን ይጠብቃሉ፤ `set_backoff_from_profile` የሃርድዌር ምስልን የራስን ማዞር እና ለሌሎች መስጠት ጥልቀት ወደ አጠቃላይ የመጠለያ አወቃቀር ይጽፋል።
- `register_reclaim`፣ `unregister_reclaim`፣ `register_wake_hook`፣ `unregister_wake_hook`፦ 1 Hz የመልሶ ማግኛ ማንሳቶችን ወይም ታግደው ሲጠብቁ ከተመለሱ በኋላ የሚነቃ ማንቂያ ኮልባክን ይጨምራሉ ወይም ያስወግዳሉ።
- `set_ui_wake`፣ `clear_ui_wake`፦ `UiWakeBridge`ን ይጭኑ ወይም ያስወግዳሉ፤ ርቀት ላይ ሲነቃ የአስተናጋጅ UI የክወና ዑደትን ያነሳሳሉ፣ እንዲሁም በእያንዳንዱ `poll_step` መጀመሪያ የዳርቻ ሎችን በራሳቸው ይገጥማሉ።
- `block_on`፦ ሥነ-ጥበብ ፊዩቸርን ይመራል። በእያንዳንዱ ዙር በመጀመሪያ ኩሪ-ዲኩሪ ትኬቶች ያጽዳል፣ የጊዜ ሳጋ እና መመልሻ ግፊት ያሳፍላል፣ አንድ ዙር ተግባር-ጋራ ቅጥያ ያሰራል፤ ማንዩ-ኩሪ ፈጥንተኛ መንገድ በአገልጋይ ሰንሰለት፣ ጸግ-ለስ ትኬቶች ወይም ሥነ-ጥበብ ማስታራት ሥራ ሲኖር በቀጥላ ቀጣይ ዙር ይገባል፣ ሶስቱም ባዶ ሲሆን ብቻ ይጠብቃል። ሰሞተር የለም እና አሳልጣው `has_dirty_reclaim()` ገበታ ሲሆን `None` ማድመስ ይደረጋል፣ ከዚህ በፊት ጠቅላ-ክፍተት ያለው በግዢ መጠበቂያ ይሰራል። አገልጋይ ባዶ ሰንሰለት ማረጋገጫ ርግብ-ቁጥርን ብቻ ያነባል፣ ዝግጁ ሜዳን አይሸፍንም። የጊዜ ሳጋ ጊዜ-ግደብ የሌለው፣ መመልሻ ሁቆን የሌለው እና አሳልጣው ዝቅ ሲሆን አንድ ዙር ሰሞተርን አይነበም፣ ርግቡ በመጨረሻው ማሳፈሪያ ላይ ይቆማል፤ ከዚያ በኋላ በተገጣጠሙ ንጽ-ራዕይ ጊዜ-ግደቶች እና ዙር ግፊቶች በመጀመሪያ ሰሞተርን በራዕይ ይሻረዱታሉ፣ ከዚያ ወደ ሙሉ ጊዜ ይቀይራሉ። በራሱ አሳልጣ ፊዩቸር ውስጥ እንደገና መግባት በቀጥታ ስህተት ይረዳል።
- `poll_step`፦ በአንድ ዙር የአካባቢው ባጀት ሳይታገድ ያስተላልፋል፤ I/Oን ለማግኘት `Duration::ZERO`ን ብቻ ይጠቀማል እና የሚጠራውን ተራራ አያግደውም፤ የአስተናጋጅ UI የክወና ዑደት ቀጣዩን መደበኛ ለመዘጋጀት `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }`ን ይመልሳል።
- `Clock` እና `LocalSpawn` ይተግበራል፤ ማፈስ በቋሚ ቅድሚያ-ተከታታይ ምልክት ይዘጋል፣ ተልእኮ ይሰርዝ፣ የሥራ ቤት-ጊዜዎችን ያገባራል እና ማሻጋሪን ይፈቃል።

`SystemClock` `Instant`ን ሥነ-ጠባይ ያድራል፣ ርግብ ባህርያዊ ናኖ ሰከንድ ነው፣ የስርዓት ምድር-ቆይታ ጊዜን ያገድ፣ በ `std` ብቻ ይሰጣል። ጥገና-መካከኛ ላይ ጠቃቢው በ `with_clock` ራሱን `Clock` ያስገባል።

### ኮር አውድ እና ተልእኮ

`CoreContext` ዝግጁ ሥርጭት፣ ሠርገኛ ተልእኮ ሠንጥብ፣ ጊዜ-ጀልባ፣ ኮር-ለ-ኮር ትኬት መጽረፊያ እና የታገለ ጊዜ ጊሮ ይይዛል።

- `new`፣ `with_now_ns`፤ ከዜሮ ወይም ከተሰጠ ውጤት ጋር ይፈጥራል።
- `enter`፦ `CoreGuard` እስኪጠፋ ድረስ ወደ ዐውድ ይገባል፤ `spawn` እና `spawn_in` በነባሪው ወይም በተወሰነ ቡድን ውስጥ ተግባራትን ይፈጥራሉ፤ `set_group_share` እና `group_share` የቡድኑን ክፍለ ድርሻ ያንብባሉ ወይም ይወስናሉ።
- `drive_budget`፣ `drive_until_idle`፣ `drain_remote`፤ አንድ ዙር አባባሊ-ቅንኝት ይሠራል፣ ባዶ እስኪደርስ ድረስ ይሠራል፣ ወይም ርቀት ትኬቶች ብቻ ይቆጣጠራል።
- `advance_time`፣ `now_ns`፣ `now_ms`፣ `next_deadline_ns`፣ `next_wakeup_ns`፣ `set_clock_anchor`፦ የጊዜ መስመርን ያራምዳሉ እና ይጠይቁታሉ፤ `next_deadline_ns` በእያንዳንዱ ማጣበቅ፣ ማስወገድ እና ማራመድ ጊዜ የሚያዘምን የተከማቸውን ውጤት ያንብባል፤ ማጠየቁ ራሱ የጊዜ ዑደቱን አይወስድም።
- `next_slab_reclaim_ns`፦ የተግባር ቦታዎች ከባዶ ሲሆኑ ለመልሶ ማግኛ የሚመጣው ቀጣዩ 1 Hz ምት ነው፤ የተከማቸ ብሎክ ሲኖር ብቻ ይመለሳል፤ ውጤቱ `u64::MAX` ላይ ደርሶ ሌላ ምት ሲጨመርበት `None` ይመለሳል።
- `register_reclaim`፣ `unregister_reclaim`፣ `register_wake_hook`፣ `unregister_wake_hook`፣ `set_remote_wake`፣ `has_active`፣ `has_queued`፣ `wake_sink`፣ `shutdown_active`፤ `wall_clock_us`፣ `wall_clock_ms`፣ `set_wall_clock_us`፣ `set_clock_anchor`፣ `set_blocking_cfg`፣ `spawn_blocking`፣ `blocking_worker_cnt`፣ `has_blocking_pool` በ`std` ሥር ብቻ ይገኛሉ።

ዝግጁ-ምደባ በ `CoreContext::drive_budget` ዘገይ `has_queued` ይሸከማል፤ `ReadyQueue`፣ `push_fifo`፣ `push_lifo`፣ `pop` ዘገይ `clear` በጋራ-ውስጣ አቀማመጥ-ዝርዝር ናቸው። `drive_budget` `DriveStat { polled, has_more }` ይመልሳል። `COOP_BUDGET` ነጻ-ሥራተኛ-መጠን ነው፤ ሴራ-ጠባይ፣ LIFO ዝቅተኛ-ገደብ ዘገይ ጋራ-ቅርጽ በጋራ-ውስጣ አቀማመጥ-ቋሚዎች ናቸው፣ ከውጭ በስም አይታወቁም።

- ነጻ መግቢያዎች፦ `spawn_local`፣ `try_spawn_local`፣ `spawn_local_in`፣ `try_spawn_local_in`፣ `sched_group`፣ `set_group_share`፣ `try_set_group_share`፣ `group_share`፣ `try_group_share`፦ ለአሁን የገቡትን ዐውድ ተጠቅመው ተግባራትን ያከፋፍላሉ፣ እንዲሁም የቡድኑን ክብደት ይጠይቁ ወይም ይስተካክላሉ።
- የተጋላጭ ማዳደግ እና ፊት ማስያ፤ `yield_now` `YieldNow` ተመልሶ አንድ ጊዜ ያሳልፋል፣ ዳግም አደራድፎን ለ FIFO ጫፍ ያስገባል፤ `maybe_yield` `MaybeYield` ይመልሳል፣ የጊዜ ቦታው ጠፋ ብቻ ከሆነ ያሳልፋል፤ `need_preempt`፣ `preempt_slice_ns` ከ `set_preempt_slice_ns` የእያንዳንዱን ኮር የተጋላጭ የጊዜ ቦታን ይመልከታሉ ወይም ያዋቀራሉ (ነጻ `DEFAULT_PREEMPT_SLICE_NS`)።
- የተመሰክረ ሥራ አደራድፎ አቋራጭ፤ `SchedGroup` (በውስጥ `DEFAULT`፣ `from_raw`፣ `as_u8`፣ `index` ያካትታል) የአቋራጭ ቁጥርን ይለያል፣ ወሰኑ `MAX_SCHED_GROUP` ነው፣ ወሰን የመጠን `DEFAULT_SHARE` ነው።
- ከፍ ማለቅ ያለ ጥገና፤ `join`፣ `try_join`፣ `select` ከ `Either` በሰጭቱ ጣሪያ ላይ ቋሚ የሥራ አገናኝ ይሰሩ፣ በአንድ ጊዜ ይመረመራሉ ወይም ይመታሉ።
- የሥራ አቀማመጫ፤ `RawTask` የሥራ ደረጃ ሥራ አደራድፎ፣ ማቃጸል፣ ማነቃት እና መገጣጠም ያቀርባል፤ `TaskSched` በሥራ ውስጥ የሚደረግ የሥራ አደራድፎ ስምምድ ነው፣ `TaskHdr` 56 ባይት ቋሚ የሥራ ርዕስ ነው፣ `current_owner_id` የአሁን ቋራ ወላጅ ቁጥርን ይመልሳል።

`JoinHandle<T>`ን የሚጠብቅ ምርጥ ተግባር በጸወት-ፍጸመ ትኩረት ወደ FIFO ንገት ይሰላል ወይም ማደቅፍት ቁርጥ ይሰላል፦ ወደፊት ተገብ ተግባሮች ተመሳሳይ ዙር ሲያበቃ ከዋለ፣ ምርጥ-ተጠቃሚውን መጀመሪያ ማስጀመር ለሁለተኛ ጊዜ መጠበቅ ብቻ ያደርገዋል። `JoinHandle<T>` `Future<Output = ExecResult<T>>` ያሳደጋል፣ `std` ስር ዚህ ትርጓሜ `io::Result<T>` ሲሆን፣ ጥገና-መካከኛ ላይ ነፃ-አከማቻ-ጠባቂ `hio_trait::IoResult<T>` ነው፤ `is_finished`፣ `cancel`፣ `detach` እና `abort` ይሰጣል። `JoinResultExt` በውጤት ላይ `exec_error`፣ `is_cancelled`፣ `is_panicked` እና `unwrap_or_cancel` ይሰጣል፣ መቋረጥን እና ፓኒክን ማጋልጠት እንዲችሉ ያደርጋል።

### ጊዜ

`TimerWheel` አራት-ደረጃ-ባይትማፕ ጊዜ-ጭንዳ ነው፤ `new`፣ `with_tick_ns`፣ `arm`፣ `disarm`፣ `advance_into`፣ `clear`፣ `next_deadline_ns` ማገበር፣ ማስታገስ፣ ማዘረጋትና ጥያቄ ይቆጣጥራሉ፤ `SLOT_CNT` ዘገይ `WHEEL_SPAN` በጋራ-ውስጣ አቀማመጥ-ቋሚዎች ናቸው፣ `NS_PER_TICK` ነጻ-ቋሚ-ስኬት ነው፣ `NS_PER_TICK_NZ` ለስኬት-ጢያ ክፉ-ሥር-ተጠቃሚ `NonZeroU64` ቅጽ ነው፤ `tick_ns` ዘገይ `span_ns` ሥራ-ጊዜ ስኬትና ማብራሪ-ረጅም-ጊዜ ይሰጣሉ። `WHEEL_SPAN` ሁሌም በስኬት ቁጥር ይቆጠራል (2²⁴ ፒንች)፣ ስለዚህ `span_ns = WHEEL_SPAN × tick_ns`፦ በቋሚ 1 ms ከ 4.7 ሰዓት ያነሰ፣ 250 µs ከ 70 ደቂቃ ያነሰ፣ 125 µs ከ 35 ደቂቃ ያነሰ።

`sleep` ከ `sleep_until` የተመሳሳይ `TimerNode` ያለውን `Sleep` ይመልሳሉ፣ ማህበር አይመዘግቡም፤ ኖድ በመጀመሪያ ጊዜ መጠየቅ ጊዜ በራሱ ጫፍ ይጀምራል፣ ስለዚህ ውስጣዊ ወደፊት ያለው ዝግጁ ከሆነ፣ ከሞከረ በኋላ የማይጠይቅ `Timeout` የመጨረሻ ጊዜ ገልጸያ ያጽፋል ብቻ፣ ኖድ አያገጣ፣ `node` ከመጀመሪያ ጊዜ ጠያቂው ዘንድ `None` ይመልሳል። `timeout` ከ `timeout_at` `Timeout<F>` ይመልሳሉ፣ የጊዜ መጥፎ `Elapsed` ይገልጻል፤ `interval` `Interval` ይመልሳል፣ `tick` በጊዜ ደረጃ ይቀጥላል ከተቆጠሩን ነጥቦች ይለቅቃል። `Deadline` `Instant` (በ `std` ብቻ) ወይም ናኖ-ሰከንድ አንቀጥፋ ይቀበላል። `TimerSlot` በአንድ ሙከራ ደግፎጊዜ `arm`፣ `arm_after`፣ `rearm`፣ `rearm_after`፣ `disarm` ከ `poll_elapsed` የሚጠቀም ዳግም ክፈት ወላት ነው፣ ለተመሳሳይ የመጨረሻ ጊዜ መተኪያ ኩራት ተግባር ነው።

`now_ns`፣ `now_ms`፣ `try_now_ns` ከ `try_now_ms` የአሁን ገቢ ደረጃ ያለ-ድግግሞሽ ሰዓት ያነቃሉ፤ `wall_clock_us`፣ `wall_clock_ms`፣ `try_wall_clock_us`፣ `try_wall_clock_ms`፣ `set_wall_clock_us` ከ `try_set_wall_clock_us` (በ `std` ብቻ) የዘፈቀደ የማስተካከል ክህመጥ ወላት ሰዓትን ያነቃሉ እና ያጽፋሉ።

`register_reclaim`፣ `try_register_reclaim` ከ `unregister_reclaim` የገቢ ደረጃ 1 Hz የማግኛ ዘንግ ይቆጣጠራሉ፣ ዘመን `RECLAIM_INTERVAL_NS` ነው፤ `TimerStat { fired, reclaimed }` በአንድ ሽግግር ያነቃሉ ኖዶችን እና የተፈጸሙ ዘንጎችን ይገልጻል። `ReclaimId` የወላጅ ደረጃን እና የወለድ ወላት ላህን ያመዝናል፣ እና `!Send` ነው፤ `ReclaimSlot` በአቆጣጠሪ መዋቅር ውስጥ በ RAII ጫፍ-ተገባሽ ግባት እና ማጥመድ ማስገባትን ይቆጣጠራል። `register_wake_hook`፣ `try_register_wake_hook`፣ `unregister_wake_hook` ከ `WakeHookId` በኤሌመንት ማቆይ መልስ ከኦም በኋላ ወዲያውኑ የሚከናወን ዝቅ-ወሳኝ ግባት ይቆጣጠራሉ።

`WeakReclaim<T>` `Rc<T>`ን ወደ ደካማ ማስገኘት ከቀነሰ በመመዝገብ፣ የማገናዛት ቁልፍ የባለቤትን ቅርብ አይራዝም፦ በህዝብ ቁልፍ ውስጥ አንድ ጊዜ ብቻ ለማሻሻል ይሞክራል፣ ባለቤቱ ቀድሞ ሲለቀቅ ወደ ነገር-የሚሰራ ለማድረግ ይቀያየራል፣ `is_alive` እና `has_reclaim` ሁለቱም `false` ይመልሳሉ፣ የግብደታ ሉፕ በዚህ መሠረት በዘላቂነት ይቆማል። `new` ባለቤቱን ያቀዳድራል፣ `is_alive` በቀጥታ ሕይወትን ይረጋግጣል።

ሰዓት ወደ `u64::MAX` ከተጠገነ በኋላ የሚቀጥል ጠገን የለም፤ የማግኛ የመጨረሻ ጊዜ ጠያቂ `None` ይመልሳል፣ መጋጋም ለመጨረሻ ጊዜ የሌለው እንደሆነ ይቆጣጠራል፣ ወላት አልፊ-ቋጭ ወይም ዘንግ በእያንዳንዱ ዙር አይዳግምም።

### የታገለ ጊዜ ጊሮ

የመግደብ ሱጥ ሙሉ በ `std` ባህሪ ውስጥ ይገኛል። `BlockingPool` በመጀመሪያው `spawn` ጊዜ የመጀመሪያውን የሥራ ቲጦር ይፈጥራል፣ ከ `idle_timeout` የሚቆጥር ባዶ-ጊዜ ከጥበቀ በኋላ ቲጦሩ በራሱ ይውጣል።

- `new(cfg)`፣ `with_wake(cfg, wake)`፦ በቅጥያዝ መሠረት ጋምባ ይፍጠራል፣ ካለው የመጨረሻው የግብደታ ሉፕ ማስደላያ ምንጭ ያካትታል።
- `spawn`፤ ማረጋገጫ ይላካል እና `BlockingHandle<R>` ይመልሳል።
- `worker_cnt`፣ `idle_cnt`፣ `pending_cnt`፣ `shutdown`፤ ቁጥሮችን ይመልከት ወይም ጊሮን ይዘጋ።
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`፤ ወሰን ደረጃ `DEFAULT_MAX_THREAD`፣ ወሰን ልቀት `DEFAULT_IDLE_TIMEOUT`፤ `WorkerInit` እያንዳንዱ ሥራ ቋራ በመጀመሪያ ሥራው ከፋጠነ የሚፈጸም አንዴ-ጊዜ ዘንግ ነው፣ ወሰን ያለ ግባር ነው፣ ዋሃ ለኢነርጂ ትርፍ ኮር ማገናኘት ወይም በኋላ QoS ለማስጀመር ሊጠቀም ይችላል።
- `BlockingHandle` `Future<Output = io::Result<R>>` ይተግበራል፣ `is_finished`፣ `cancel` እና `abort` ይሰጣል፣ እጅን ማጭላት ተልእኮን ይሰርዝ።
- `spawn_blocking`፣ `try_spawn_blocking` ከ `worker_stack_byte`፤ ወደ አሁን ገቢ ደረጃ ዕጅ-ገብ ማስገባት፣ ወይም የሥራ ቋራ ጣሪያ መጨረሻን ማስላት (ግባ-ቀር 8 MiB፣ `RUST_MIN_STACK` ተገባች)።

### ኮር-ለ-ኮር ድሣሽ እና ስህተት

- `WakeDrainQueue` ከ `WakeReturn`፤ `WakeDrainQueue` የወላጅ ቋራ ጫፍ ላይ ያለ የጠቅላ መጋቢያ ነው፣ `set_remote_wake` የዙር መነቃቂ ምንጭ ያጭርታል፤ `WakeReturn` ወደ ሩቅ ቋራ የሚሰጥ የመጋቢያ አቀማመጫ ነው። ከኮር-ተባባሪ ጠቅሎች በቀጥታ በሥራ መዝገብ መጋቢያ ጠቅላ ላይ ይወርዳሉ፣ ማንኛውንም መዝገብ አይሟጉም እና ማቋቋም አያጣሉም፤ መጋቢያ በወለድ ዳግም ይጠቀማል፣ የወለድ አልፈነበነው ጠቅላ ከመላኪያዊያ ወደ ዳግም ይመለሳል፣ ደረጃ ከሞሰበለ በኋላ ወደ ማሽን-ውስጥ ዳግም-ጠቀም ጽወት ይመለሳል።
- `CoreState` ከ `TaskWakeRef`፤ `CoreState` ከቋራ-ተባባሪ ዕንቁጣት መጠለያን ያጠርፋል፣ `CORE_RUNNING`፣ `CORE_SLEEPING`፣ `CORE_NOTIFIED` ከ `CORE_PENDING` አራት የሁኔታ ዋጋዎችን ያስተላልፋል፤ `TaskWakeRef` 8 ባይት ዜሮ-አቶሚክ ቀጥተኛ መነቃቂ ገበያ ነው፣ በወላጅ ቋራ ይገጥላል፣ መነቃቂ እና መልቀቅ ሁለቱም ዜሮ-አቶሚክ ናቸው።
- `UiWakeBridge`፤ በዋሃ `UiWakeAdapter` ዙርያ ከቋራ-ተባባሪ መነቃቂ ምልክቶችን ያጣመራል፣ `new`፣ `adapter`፣ `is_armed` ከ `rearm_latch` ያቀርባል።
- `BareCoreTlsSlot` ከ `register_bare_tls_hook`፤ በ `not(feature = "std")` ብቻ ይቀርባል፣ በባር-ብቾት ዋሃ ላይ የእያንዳንዱን ኮር ቋሚ ወላት እና ግባት ለማስተላለፍ ይሠራል።
- `ExecError`：የተሰራ ሥራ መሰረዝ፣ የተሰራ ሥራ መደናገጥ፣ አፈጻጸም አማካሪ መጥፎት እና አፈጻጸም አማካሪ መዝጋትን ይለያያል፤ `std` ሥር ወደ `std::io::Error`፣ በቀጥታ ማሽን ላይ ደግሞ ወደ `hio_trait::IoError` ይለወጣል፣ የተወሰነውም ምክንያት በመጀመሪያው የስርዓት ኮድ ሜዳ ውስጥ ይመዘገባል፤ ስለዚህ `JoinResultExt` አሁንም መሰረዝንና መደናገጥን ሊለይ ይችላል። `TaskWakeRef` 8 ባይት ያለ አቶማይክ ሃንድልን፣ `TaskHdr` ደግሞ 56 ባይትን ይጠብቃል፤ ሁለቱም በኮምፓይል ጊዜ `assert_size!` ተወስነዋል።

## ፍጥነት ፍተና ዝርዝር

${ ./bench/detail.md }
