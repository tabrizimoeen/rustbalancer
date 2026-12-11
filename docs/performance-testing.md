# اجرای مستقل تست و بنچمارک RustBalancer

همهٔ فرمان‌ها را از ریشهٔ پروژه اجرا کنید. ابزارها فقط روی loopback اجرا می‌شوند،
سه backend آزمایشی و پروکسی خودشان را ایجاد می‌کنند و در پایان آن‌ها را می‌بندند.
سرویس فعلی شما هدف این تست‌ها نیست. به Python 3.11 یا جدیدتر و Rust stable نیاز است؛
پکیج Python اضافی لازم نیست.

## Windows با Ubuntu در WSL

```powershell
# همهٔ کنترل‌های Rust، تست Load، Stress، Soak سی‌دقیقه‌ای و بنچمارک شش الگوریتم
.\tools\test-performance.ps1 -Suite all -SoakMinutes 30 -Verify

# فقط بنچمارک الگوریتم‌ها، سه تکرار برای هر الگوریتم
.\tools\test-performance.ps1 -Suite algorithms -Repeats 3

# بار ثابت، فشار پلکانی یا Soak به‌صورت مستقل
.\tools\test-performance.ps1 -Suite load
.\tools\test-performance.ps1 -Suite stress
.\tools\test-performance.ps1 -Suite soak -SoakMinutes 30

# سناریوی وزن‌های متفاوت؛ نتایج را جدا از حالت وزن برابر مقایسه کنید
.\tools\test-performance.ps1 -Suite algorithms -Weights 5,2,1 -AlgorithmClients 32 -Repeats 3

# بررسی سریع کارکرد ابزارها؛ این اجرا Soak واقعی محسوب نمی‌شود
.\tools\test-performance.ps1 -Suite all -Smoke
```

نام توزیع با `-Distro Ubuntu` قابل تغییر است. اگر PowerShell اجرای فایل اسکریپت
را مسدود کرد، بدون تغییر تنظیم دائمی می‌توانید مستقیماً از WSL استفاده کنید:

```powershell
wsl -d Ubuntu -- python3 tools/run_performance.py --suite algorithms --repeats 3
```

### رفع timeout آماده‌سازی در WSL با Docker یا Kubernetes

بنچمارک TCP اتصال‌های کوتاه زیادی ایجاد می‌کند. اگر قوانین شبکهٔ میزبان این
اتصال‌ها را رهگیری کنند، جدول `nf_conntrack` می‌تواند پر شود و حتی آماده‌سازی
backend محلی هم timeout شود. برای مشاهدهٔ وضعیت فعلی:

```powershell
wsl -d Ubuntu -- cat /proc/sys/net/netfilter/nf_conntrack_count /proc/sys/net/netfilter/nf_conntrack_max
```

برای این محیط، workload را در فضای شبکهٔ جدا با loopback خودش اجرا کنید:

```powershell
.\tools\test-performance.ps1 -Suite algorithms -Repeats 3 -IsolatedNetwork -SkipBuild
```

این گزینه با `unshare --net` یک فضای شبکهٔ موقت می‌سازد و فقط برای ساخت آن از
کاربر root در WSL استفاده می‌کند؛ runner، backendها و پروکسی با کاربر عادی اجرا
می‌شوند. تنظیمات conntrack و شبکهٔ میزبان تغییر نمی‌کنند. به `unshare`، `ip`،
`bash` و `runuser` در Ubuntu نیاز است. این فضا دسترسی شبکهٔ خارجی ندارد؛ ابتدا
build و دریافت dependencyها را در محیط عادی انجام دهید و سپس از `-SkipBuild`
استفاده کنید. اعداد این اجرا را فقط با اجراهایی با محیط شبکهٔ یکسان مقایسه کنید.

در خطای آماده‌سازی، آخرین خطای probe و وضعیت conntrack در گزارش ثبت می‌شود.
لاگ‌های فرایندهای بنچمارک TCP نیز در `algorithms-logs/` کنار `algorithms.json`
باقی می‌مانند. اجرای ناموفق قبلی را به‌عنوان نتیجهٔ معتبر استفاده نکنید.

فرمان اصلی build نسخهٔ release را انجام می‌دهد. فقط وقتی باینری از قبل ساخته شده
و تغییری نکرده است، از `-SkipBuild` استفاده کنید. `-Verify` علاوه بر build،
formatting، check، Clippy سخت‌گیرانه و تمام تست‌های workspace را اجرا می‌کند.

## Linux یا ترمینال Ubuntu

```sh
python3 tools/run_performance.py --suite all --soak-minutes 30 --verify
python3 tools/run_performance.py --suite algorithms --repeats 3
python3 tools/run_performance.py --suite algorithms --weights 5 2 1
python3 tools/run_performance.py --suite soak --soak-minutes 480
python3 tools/run_performance.py --help
```

روی Windows بومی هم اسکریپت‌های Python قابل اجرا هستند، اما ساخت Rust به toolchain
و linker بومی نیاز دارد. خواندن RSS و تعداد file descriptor از `/proc` مخصوص Linux
است؛ روی سایر سیستم‌ها این فیلدها `null` خواهند بود. بنچمارک hash به امکان bind کردن
آدرس‌های `127.0.0.2` تا `127.0.0.33` نیاز دارد؛ اجرای چند IP در این پروژه روی WSL
بررسی می‌شود.

## سناریوها و معیارها

| سناریو | تنظیم پیش‌فرض | نتیجه‌ای که بررسی می‌شود |
| --- | --- | --- |
| Load | ۶۰ ثانیه، ۱۶ کلاینت، اتصال ماندگار HTTP/1.1 | نرخ پاسخ موفق، خطا، p95 و p99 |
| Stress | هر پله ۳۰ ثانیه، ۱۶، ۳۲، ۶۴، ۱۲۸ و ۲۵۶ کلاینت | رفتار زیر فشار با سقف ثابت ۳۲ درخواست فعال |
| Recovery | بعد از Stress، ۶۰ ثانیه با ۱۶ کلاینت | برگشت پاسخ‌گویی بدون خطا پس از کاهش فشار |
| Soak | ۳۰ دقیقه با ۱۶ کلاینت | خطا و تأخیر هر ۳۰ ثانیه، RSS و تعداد descriptor |
| Algorithms | شش الگوریتم، هرکدام سه تکرار ۲۰ثانیه‌ای با ۳۲ کلاینت | اتصال موفق در ثانیه، p95/p99 و سهم هر backend |

اجرای کامل با تنظیمات پیش‌فرض حدود ۴۲ دقیقه به‌اضافهٔ زمان build طول می‌کشد.
پروکسی HTTP در همهٔ مراحل یک فرایند ثابت است؛ بین Load، Stress، Recovery و Soak
راه‌اندازی مجدد نمی‌شود. Soak مستقل هم یک فرایند را در تمام مدت حفظ می‌کند.
پروکسی برای هر تکرار بنچمارک الگوریتم مجدداً راه‌اندازی می‌شود و ترتیب الگوریتم‌ها
بین تکرارها می‌چرخد. تست‌ها هم‌زمان اجرا نمی‌شوند. پروکسی با یک worker از Tokio
و logging خاموش اجرا می‌شود؛ backendهای آزمایشی یک فرایند Python مشترک دارند.

در Load، Recovery، Soak و warmup، نرخ خطای مجاز پیش‌فرض صفر و p99 حداکثر ۱۰۰۰ms است؛
این شرط برای کل مرحله و تک‌تک بازه‌های نمونه‌برداری بررسی می‌شود. این آستانه صرفاً
معیار اولیهٔ محلی است، نه SLO محصول. هر پاسخ 200 باید طول، محتوا و شناسهٔ backend
درست داشته باشد. همهٔ backendها باید در هر مرحلهٔ HTTP پاسخ بدهند.

در Stress، خطاهای HTTP مانند 503 شمارش و گزارش می‌شوند و به‌تنهایی شکست تست نیستند؛
پروکسی باید زنده بماند، پاسخ موفق بدهد، محتوای خراب تولید نکند و در Recovery معیارهای
عادی را پاس کند. بنابراین PASS در Stress به معنی «بدون خطا بودن زیر فشار» نیست.
این تست عمداً `max_in_flight=32` را ثابت نگه می‌دارد و ظرفیت سخت‌افزار را تعیین نمی‌کند.

در بنچمارک الگوریتم‌ها هیچ خطای کامل‌شده‌ای مجاز نیست. هر درخواست اتصال جدید دارد
و زمان اتصال در latency حساب می‌شود. الگوریتم‌های hash به IP مبدأ وابسته‌اند؛ به همین
دلیل ۳۲ IP مبدأ استفاده می‌شود، اما سهم مساوی یا رسیدن به همهٔ backendها شرط پذیرش
آن‌ها نیست. وزن برابر پیش‌فرض برای مقایسهٔ یکسان است؛ سناریوی `5,2,1` رفتار وزن‌دار
را جداگانه اندازه می‌گیرد. الگوریتم‌ها عبارت‌اند از:

`round_robin`, `smooth_weighted_round_robin`, `least_connections`,
`weighted_least_connections`, `ip_hash`, `consistent_hash`.

## گزارش‌ها

هر اجرا پوشهٔ جدیدی با زمان UTC در `benches/results/` می‌سازد و مسیر آن را چاپ می‌کند:

- `SUMMARY.txt`: خلاصهٔ خوانا از نتایج.
- `summary.json`: وضعیت کل اجرا، فرمان‌ها و exit code هر مرحله.
- `endurance.json`: نتیجهٔ مراحل HTTP، نمونه‌های منابع و معیارهای پذیرش.
- `endurance.jsonl`: نمونه‌های دوره‌ای که حین اجرا روی دیسک نوشته می‌شوند.
- `algorithms.json`: تکرارهای هر الگوریتم، توزیع backend و میانهٔ نتایج تکرارها.
- فایل‌های `.log`: خروجی کنترل‌های Rust و تست‌ها.

Exit code صفر یعنی همهٔ مراحل درخواست‌شده پاس شده‌اند. فایل ناقص یا اجرای قطع‌شده
نباید به عنوان PASS استفاده شود. `Ctrl+C` اجرا را متوقف می‌کند؛ گزارش‌های نوشته‌شده
تا آن لحظه برای بررسی باقی می‌مانند. برای نمایش دوبارهٔ گزارش بدون اجرای تست:

```sh
python3 tools/performance_summary.py benches/results/نام-پوشه-اجرا
```

گزارش نگه‌داری‌شدهٔ پروژه مربوط به اجرای سی‌دقیقه‌ای است:

```sh
python3 tools/performance_summary.py benches/results/20261207-061855-750961Z
```

فقط `SUMMARY.txt` و سه فایل `summary.json`، `endurance.json` و `algorithms.json`
از این اجرا نگه‌داری می‌شوند. گزارش‌ها و خروجی‌های موقت اجراهای قبلی پاک شده‌اند.

Latency فقط برای پاسخ‌های موفق محاسبه می‌شود و خطاها جدا گزارش می‌شوند. histogram
به‌جای نگهداری زمان تک‌تک درخواست‌ها، از bucket با دقت ۰٫۱ms استفاده می‌کند؛ صدک‌ها
کران بالای bucket هستند. درخواست‌هایی که در مرز پایان مرحله هنوز تمام نشده‌اند،
در `censored_at_deadline` ثبت می‌شوند و وارد نرخ خطا یا صدک‌ها نمی‌شوند.

تغییر RSS یا descriptor شاهدی برای بررسی است؛ ابزار از روی دو نقطهٔ حافظه حکم قطعی
دربارهٔ نشت صادر نمی‌کند. بارساز، backendها و پروکسی روی یک دستگاه مشترک‌اند؛ اعداد
ظرفیت production یا رتبه‌بندی عمومی الگوریتم‌ها نیستند. HTTP/2، TLS، gRPC، WebSocket،
ترافیک خارجی و خرابی backend در این workload سنجیده نمی‌شوند. هنگام مقایسه، سایر
کارهای سنگین دستگاه را متوقف و تنظیمات، مدت، وزن‌ها و نسخهٔ باینری را ثابت نگه دارید.

## تنظیمات دقیق‌تر

```sh
python3 tools/endurance_http.py --mode stress --stress-clients 16 32 64 128 256 \
  --stress-seconds 60 --max-in-flight 32 --max-p99-ms 100 \
  --output benches/results/custom-stress.json
python3 tools/endurance_http.py --mode soak --soak-seconds 1800 --sample-seconds 30 \
  --clients 16 --output benches/results/custom-soak.json
python3 tools/benchmark_algorithms.py --seconds 60 --repeats 5 --clients 64 \
  --source-ips 64 --weights 5 2 1 --output benches/results/custom-algorithms.json
```

ابزارهای پایین‌سطح build انجام نمی‌دهند و مسیر `--output` را جایگزین می‌کنند؛ برای
نگهداری خودکار تاریخچه از `run_performance.py` یا wrapper PowerShell استفاده کنید.

## مقایسهٔ انتخاب مقصد TCP

برای مقایسهٔ تغییر الگوریتم، ابتدا باینری release قبلی را خارج از checkout نگه دارید،
سپس نسخهٔ جدید را با همان toolchain و تنظیمات بسازید. بنچمارک مستقل انتخاب نامزد
دو مسیر «فقط اولین نامزد» و «پیمایش همهٔ جایگزین‌ها» را برای LC، WLC و rendezvous
در poolهای ۳، ۳۲ و ۲۵۶تایی اندازه می‌گیرد:

```sh
cargo bench --locked -p lb-balancing --bench selection -- --save-baseline before
# پس از تغییر کد:
cargo bench --locked -p lb-balancing --bench selection -- --baseline before
```

مقایسهٔ native اتصال‌های جدید و DHAT به صورت ترتیبی اجرا می‌شود؛ خروجی باید خارج از
پروژه باشد. هر حالت native سه تکرار پنج‌ثانیه‌ای و یک ثانیه warmup دارد. CPU پروکسی
از اختلاف نمونه‌های انتهای warmup و بار محاسبه می‌شود. DHAT برای ۱۰۰ و ۱۰۰۰ اتصال
اجرا می‌شود تا شیب تخصیص حافظه از هزینهٔ ثابت startup جدا شود؛ این شیب یک تخمین است.

```powershell
.\tools\test-protocols.ps1 -Mode selection-study `
  -BeforeBinary /home/user/.cache/rustbalancer-before-selection `
  -RustBalancer /home/user/.cache/rustbalancer-target/release/load-balancer `
  -OutputDirectory /home/user/.cache/rustbalancer-selection-study-final -Seconds 5
```

روی Linux مستقیم از `python3 tools/selection_study.py --before OLD --after NEW
--output /tmp/selection-study --seconds 5` استفاده کنید. wrapper ویندوز به شارژر نیاز
دارد، درخواست موقت بیدارماندن می‌گیرد و وقفه‌های suspend/resume را ممیزی می‌کند.
برای اجرای هدفمند، `benchmark_algorithms.py` گزینه‌های `--backends 3|32|256` و
`--algorithms` دارد؛ `tcp_profile.py --tools dhat` فقط تخصیص‌ها را پروفایل می‌کند.
نتیجهٔ profiler معیار ظرفیت نیست. اندازه‌گیری کوتاه روی میزبان مشترک برای ادعای
افزایش conn/s یا کاهش p99 در production کافی نیست. دادهٔ خام خارج از Git نگه‌داری
می‌شود و خلاصهٔ قابل بازبینی در `PROJECT_STATUS.md` ثبت می‌شود.
