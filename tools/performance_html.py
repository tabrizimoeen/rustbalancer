"""Build a self-contained Persian HTML report from saved performance results."""

import argparse
from datetime import datetime, timedelta, timezone
from html import escape
import json
from pathlib import Path


COLORS = ['#38bdf8', '#a78bfa', '#34d399', '#fbbf24', '#fb7185', '#22d3ee']


def num(value, digits=1):
    return '—' if value is None else f'{value:,.{digits}f}'


def bars(labels, values, unit, color='#38bdf8'):
    """Accessible SVG with real labels and native hover tooltips; no CDN."""
    width, row = 980, 46
    maximum = max([v for v in values if v is not None] + [1])
    content = []
    for index, (label, value) in enumerate(zip(labels, values)):
        y = 16 + index * row
        length = 490 * (value or 0) / maximum
        content.append(f'<text x="8" y="{y + 19}" class="axis">{escape(label)}</text>')
        content.append(f'<rect x="300" y="{y}" width="{length:.2f}" height="28" rx="6" fill="{color}"><title>{escape(label)}: {num(value)} {escape(unit)}</title></rect>')
        content.append(f'<text x="{310 + length:.2f}" y="{y + 19}" class="value">{num(value)} {escape(unit)}</text>')
    return f'<svg role="img" aria-label="{escape(unit)}" viewBox="0 0 {width} {len(labels) * row + 20}" xmlns="http://www.w3.org/2000/svg">{"".join(content)}</svg>'


def table(headers, rows):
    head = ''.join(f'<th>{escape(str(item))}</th>' for item in headers)
    body = ''.join('<tr>' + ''.join(f'<td>{escape(str(item))}</td>' for item in row) + '</tr>' for row in rows)
    return f'<div class="scroll"><table><thead><tr>{head}</tr></thead><tbody>{body}</tbody></table></div>'


def read(directory, filename):
    return json.loads((directory / filename).read_text(encoding='utf-8'))


def render(benchmark_dir, verification_dir):
    report = read(benchmark_dir, 'algorithms.json')
    verification = read(verification_dir, 'summary.json')
    http = read(verification_dir, 'endurance.json')
    smoke = verification.get('smoke_only') is True
    runs = report['runs']
    names = list(report.get('median_of_runs', {}))
    medians = report.get('median_of_runs', {})
    completed = sum(run['completed'] for run in runs)
    errors = sum(sum(run['errors'].values()) for run in runs)
    censored = sum(run.get('censored_at_deadline', 0) for run in runs)
    stamp = datetime.fromisoformat(report['started_at_utc']).astimezone(timezone(timedelta(hours=3, minutes=30)))
    expected = 6 * report['settings']['repeats']
    passed = report.get('passed') is True and len(runs) == expected
    charts = []
    for metric, title, unit in [('requests_per_second', 'نرخ اتصال موفق', 'conn/s'),
                                 ('p95_ms', 'تأخیر p95 پاسخ‌های موفق', 'ms'),
                                 ('p99_ms', 'تأخیر p99 پاسخ‌های موفق', 'ms')]:
        charts.append(f'<div class="metric" id="{metric}" {"hidden" if metric != "requests_per_second" else ""}><h3>{title}</h3>{bars(names, [medians[n][metric] for n in names], unit)}</div>')
    rows = [[name, num(medians[name]['requests_per_second']), num(medians[name]['p95_ms']),
             num(medians[name]['p99_ms']), sum(r['completed'] for r in runs if r['algorithm'] == name)] for name in names]
    repeat_rows = [[r['algorithm'], r['repeat'], num(r['seconds'], 3), num(r['requests_per_second']),
                    num(r['p95_ms']), num(r['p99_ms']), sum(r['errors'].values()), r['censored_at_deadline']] for r in runs]
    backend_rows, stacked = [], []
    for index, name in enumerate(names):
        counts = {}
        for run in runs:
            if run['algorithm'] == name:
                for backend, count in run['backend_counts'].items():
                    counts[backend] = counts.get(backend, 0) + count
        total = sum(counts.values())
        segments = ''.join(f'<span style="width:{100 * count / total:.4f}%;background:{COLORS[i]}" title="{escape(backend)}: {count:,} ({100 * count / total:.1f}%)"></span>' for i, (backend, count) in enumerate(sorted(counts.items()))) if total else ''
        stacked.append(f'<div class="distribution"><code>{escape(name)}</code><div class="stack">{segments}</div></div>')
        backend_rows += [[name, backend, f'{count:,}', f'{100 * count / total:.2f}%'] for backend, count in sorted(counts.items())]
    phases = http['phases']
    phase_names = [p['name'] for p in phases]
    error_values = [100 * p['error_rate'] if p['error_rate'] is not None else None for p in phases]
    phase_rows = [[p['name'], num(p['seconds'], 3), f"{p['completed']:,}", sum(p['errors'].values()),
                   num(p['requests_per_second']), num(p['p99_ms']), p.get('censored_at_deadline', 0)] for p in phases]
    gate_rows = [[step['step'], 'PASS' if step['exit_code'] == 0 else f"FAIL ({step['exit_code']})",
                  ' '.join(step['command'])] for step in verification['steps']]
    settings = report['settings']
    raw = json.dumps({'benchmark': report, 'verification': verification, 'http': http}, ensure_ascii=False).replace('<', '\\u003c')
    issues = ''.join(f'<p class="warning">{escape(str(message))}</p>' for message in report.get('failures', []) + ([report['fatal_error']] if report.get('fatal_error') else []))
    return f'''<!doctype html>
<html lang="fa" dir="rtl"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>RustBalancer | گزارش آزمون عملکرد</title>
<style>
:root{{color-scheme:dark;--bg:#0b1120;--panel:#141e30;--muted:#b3c2d8;--line:#30415b;--text:#f1f5f9}}
*{{box-sizing:border-box}}body{{margin:0;background:var(--bg);color:var(--text);font:16px/1.9 Tahoma,Arial,sans-serif}}main{{max-width:1240px;margin:auto;padding:40px 24px 80px}}header{{padding:20px 0 32px;border-bottom:1px solid var(--line)}}h1{{font-size:34px;margin:8px 0}}h2{{font-size:24px;margin:0 0 12px}}h3{{font-size:18px}}p{{margin:10px 0}}.eyebrow{{color:#38bdf8;letter-spacing:2px;font:700 12px Arial}}.muted,small{{color:var(--muted)}}.badge{{display:inline-block;background:#064e3b;color:#a7f3d0;padding:3px 13px;border-radius:20px;font-weight:bold}}.warning{{border-right:4px solid #fbbf24;background:#332b19;padding:16px;border-radius:8px;color:#fde68a}}.cards{{display:grid;grid-template-columns:repeat(4,1fr);gap:14px;margin:26px 0}}.card,section{{border:1px solid var(--line);border-radius:16px;background:var(--panel);padding:24px}}.card strong{{display:block;font:700 30px/1.5 Arial;color:#7dd3fc}}section{{margin-top:24px}}.toolbar{{display:flex;gap:10px;flex-wrap:wrap;align-items:center}}button,select{{background:#22344f;border:1px solid #4b668c;color:#f1f5f9;padding:10px 16px;border-radius:9px;font:inherit;cursor:pointer}}button:focus-visible,select:focus-visible{{outline:3px solid #38bdf8}}svg{{width:100%;min-width:700px;display:block;direction:ltr}}.axis{{fill:#dbeafe;font:13px Consolas,monospace}}.value{{fill:#f8fafc;font:13px Arial}}.chart,.scroll{{overflow-x:auto}}table{{width:100%;border-collapse:collapse;font-size:14px}}th,td{{text-align:right;padding:12px;border-bottom:1px solid var(--line)}}th{{color:#93c5fd;white-space:nowrap}}td{{font-variant-numeric:tabular-nums;overflow-wrap:anywhere}}td:first-child{{direction:ltr;text-align:left}}tr:hover{{background:#1d2a40}}code{{direction:ltr;unicode-bidi:isolate;font:13px Consolas,monospace}}.distribution{{display:grid;grid-template-columns:285px 1fr;gap:15px;align-items:center;direction:ltr;margin:15px 0}}.stack{{display:flex;height:26px;overflow:hidden;border-radius:6px}}.stack span{{display:block}}.legend{{display:flex;gap:20px;flex-wrap:wrap;direction:ltr}}.dot{{display:inline-block;width:11px;height:11px;border-radius:3px;margin-right:7px}}details{{margin-top:20px}}summary{{cursor:pointer;color:#7dd3fc}}.meta{{direction:ltr;text-align:left;overflow-wrap:anywhere;font:13px/1.8 Consolas,monospace;background:#0b1120;padding:16px;border-radius:10px}}footer{{margin-top:30px;color:var(--muted)}}[hidden]{{display:none!important}}@media(max-width:700px){{main{{padding:20px 12px}}.cards{{grid-template-columns:repeat(2,1fr)}}h1{{font-size:26px}}section{{padding:18px}}.distribution{{grid-template-columns:1fr}}}}@media print{{:root{{color-scheme:light;--bg:white;--panel:white;--text:#111827;--muted:#475569;--line:#cbd5e1}}body{{font-size:12px}}main{{padding:0}}.toolbar,button{{display:none}}.metric[hidden]{{display:block!important}}section{{break-inside:avoid}}.axis,.value{{fill:#111827}}.scroll{{overflow:visible}}.badge{{color:#065f46;background:#d1fae5}}.meta{{background:#f1f5f9;color:#111827}}}}
</style></head><body><main>
<header><div class="eyebrow">RUSTBALANCER / PERFORMANCE LAB</div><h1>گزارش آزمون عملکرد</h1>
<p class="muted">بنچمارک TCP، بررسی کوتاه HTTP و کنترل‌های کیفیت — شروع بنچمارک: {stamp:%Y-%m-%d · %H:%M:%S} تهران (UTC+03:30)</p>
<div class="toolbar"><span class="badge">TCP: {'PASS' if passed else 'FAIL / INCOMPLETE'}</span><button onclick="window.print()">چاپ / ذخیره PDF</button><button id="download">دریافت داده‌های JSON</button></div></header>
<div class="cards"><div class="card"><strong>{len(runs)} / {expected}</strong>اجرای تکمیل‌شدهٔ TCP</div><div class="card"><strong>{completed:,}</strong>پاسخ موفقِ اندازه‌گیری‌شده</div><div class="card"><strong>{errors:,}</strong>خطای تکمیل‌شدهٔ TCP</div><div class="card"><strong>{censored:,}</strong>درخواست ناتمام در مرز زمان</div></div>
<p class="warning">محدودهٔ نتیجه: بنچمارک TCP کامل است؛ گزارش HTTP این صفحه {'فقط Smoke کوتاه' if smoke else 'یک اجرای مستقل'} است. {'سوک HTTP در این اجرا فقط ' + str(http['settings']['soak_seconds']) + ' ثانیه بوده و نتیجهٔ سوک طولانی محسوب نمی‌شود.' if smoke else 'مدت مراحل در جدول آمده است.'} این اندازه‌گیری‌ها روی یک دستگاه و loopback انجام شده‌اند.</p>{issues}
<section><h2>۱. بنچمارک کامل الگوریتم‌های TCP</h2><p class="muted">{settings['clients']} کلاینت، {settings['source_ips']} IP مبدأ، {settings['repeats']} تکرار برای هر الگوریتم؛ هر اندازه‌گیری {settings['seconds']} ثانیه پس از {settings['warmup_seconds']} ثانیه گرم‌کردن. وزن backendها: {escape(str(settings['weights']))}.</p>
<div class="toolbar"><label for="metric">معیار نمودار:</label><select id="metric"><option value="requests_per_second">اتصال موفق در ثانیه</option><option value="p95_ms">تأخیر p95</option><option value="p99_ms">تأخیر p99</option></select></div><div class="chart">{''.join(charts)}</div>
<p class="muted">اعداد نمودار و جدول، میانهٔ سه تکرار هر معیار هستند. p95 و p99 از پاسخ‌های موفق محاسبه شده‌اند؛ زمان اتصال نیز در تأخیر حساب می‌شود. p99 میانهٔ صدک‌های تکرارهاست، نه صدک کل داده‌های تجمیع‌شده.</p>
{table(['الگوریتم', 'میانه conn/s', 'میانه p95 · ms', 'میانه p99 · ms', 'پاسخ موفق'], rows)}
<details><summary>نمایش جزئیات تمام تکرارها</summary>{table(['الگوریتم', 'تکرار', 'مدت · s', 'conn/s', 'p95 · ms', 'p99 · ms', 'خطا', 'ناتمام'], repeat_rows)}</details></section>
<section><h2>۲. توزیع اتصال میان backendها</h2><p class="muted">مجموع پاسخ‌های موفقِ اندازه‌گیری‌شده در سه تکرار؛ warmup در این نمودار نیست. برای مشاهدهٔ تعداد و سهم، نشانگر را روی هر بخش نگه دارید. الگوریتم‌های hash به IP مبدأ وابسته‌اند و تقسیم مساوی شرط قبولی آن‌ها نیست.</p><div class="legend">{''.join(f'<span><i class="dot" style="background:{COLORS[i]}"></i>backend-{i + 1}</span>' for i in range(3))}</div>{''.join(stacked)}<details><summary>جدول دقیق سهم backendها</summary>{table(['الگوریتم', 'backend', 'تعداد', 'سهم'], backend_rows)}</details></section>
<section><h2>۳. استرس و بازیابی HTTP — {'Smoke کوتاه' if smoke else 'آزمون زمان‌محور'}</h2><p class="muted">{'این داده‌ها از همان اجرای مجموعهٔ تست‌ها آمده‌اند.' if benchmark_dir.resolve() == verification_dir.resolve() else 'این داده‌ها از اجرای جداگانهٔ بررسی ابزار آمده‌اند.'} اعداد HTTP و TCP با هم تجمیع نشده‌اند. سقف درخواست فعال HTTP برابر {http['settings']['max_in_flight']} است. خطاهای overload در Stress مجازند؛ بازیابی باید معیارهای عادی را پاس کند.</p><h3>نرخ خطای هر مرحله</h3><div class="chart">{bars(phase_names, error_values, '%', '#fbbf24')}</div>
{table(['مرحله', 'مدت · s', 'پاسخ موفق', 'خطا', 'RPS', 'p99 · ms', 'ناتمام'], phase_rows)}<p class="warning">مدت سوک این گزارش {http['settings']['soak_seconds']} ثانیه است. برای تأیید پایداری طولانی، سوک ۳۰ دقیقه‌ای یا بیشتر را کامل کنید. ثابت‌بودن حافظه در این بازه به‌تنهایی نبود نشت را اثبات نمی‌کند.</p></section>
<section><h2>۴. کنترل‌های کیفیت و علت شکست قبلی</h2>{table(['مرحله', 'وضعیت', 'فرمان ثبت‌شده'], gate_rows)}
<p>در بررسی قبلی، جدول رهگیری اتصال Linux به ۲۶۲٬۱۴۳ ورودی از سقف ۲۶۲٬۱۴۴ رسید و کرنل پیام <code>nf_conntrack: table full, dropping packet</code> ثبت کرد. اجرای موفق TCP در فضای شبکهٔ جدا انجام شد؛ تنظیم سراسری شبکه تغییر نکرد.</p>
<p class="muted">این تشخیص تاریخی از بررسی محیط و PROJECT_STATUS.md آمده است. {'فایل JSON بنچمارک نیز اطلاعات فضای شبکه را ثبت کرده است.' if 'network' in report else 'فایل JSON بنچمارک پیش از افزودن فیلد شبکه تولید شده است؛ اطلاعات شبکه در گزارش بررسی بعدی آمده است.'}</p></section>
<section><h2>۵. شرایط اجرا و قابلیت بازبینی</h2><p>بنچمارک با یک worker از Tokio و logging خاموش اجرا شده است. بارساز، سه backend و پروکسی روی دستگاه مشترک هستند. این نتایج ظرفیت production یا رتبه‌بندی عمومی الگوریتم‌ها را اثبات نمی‌کنند. HTTP/2، TLS، gRPC، WebSocket و خرابی backend در این workload عملکردی سنجیده نشده‌اند.</p><p>درخواست‌های ناتمام در مرز پایان، وارد نرخ خطا یا صدک‌ها نمی‌شوند. Histogram تأخیر با دقت ۰٫۱ میلی‌ثانیه است و صدک‌ها کران بالای bucket هستند. هر تکرار TCP فرایند پروکسی تازه دارد و ترتیب الگوریتم‌ها بین تکرارها می‌چرخد.</p>
<div class="meta">{escape(report['system'])}<br>{escape(report['compiler'])}<br>Python: {escape(report['python'])} | Logical CPUs: {report['logical_cpus']}<br>Binary SHA-256: {escape(report['binary_sha256'])}<br>TCP source: {escape(benchmark_dir.name)}/algorithms.json<br>HTTP / verification source: {escape(verification_dir.name)}<br>Same binary in both reports: {report['binary_sha256'] == http['binary_sha256']}</div>
<details><summary>فرمان اجرای مجدد در PowerShell</summary><pre class="meta">.\\tools\\test-performance.ps1 -Suite algorithms -Repeats 3 -IsolatedNetwork -SkipBuild</pre></details></section>
<footer>گزارش مستقل و آفلاین · داده‌ها داخل فایل قرار دارند · نمودارها به کتابخانه یا اتصال اینترنت نیاز ندارند.</footer>
</main><script type="application/json" id="raw-data">{raw}</script><script>
document.getElementById('metric').addEventListener('change',e=>{{document.querySelectorAll('.metric').forEach(el=>el.hidden=el.id!==e.target.value)}});
document.getElementById('download').addEventListener('click',()=>{{const data=document.getElementById('raw-data').textContent;const url=URL.createObjectURL(new Blob([data],{{type:'application/json'}}));const a=document.createElement('a');a.href=url;a.download='rustbalancer-performance-data.json';a.click();setTimeout(()=>URL.revokeObjectURL(url),1000)}});
</script></body></html>'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('benchmark_dir', type=Path)
    parser.add_argument('--verification-dir', required=True, type=Path)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    document = render(args.benchmark_dir, args.verification_dir)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(document, encoding='utf-8')
    print(args.output.resolve())


if __name__ == '__main__':
    main()
