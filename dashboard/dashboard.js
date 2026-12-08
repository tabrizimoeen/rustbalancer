"use strict";

const reload = document.querySelector("#reload");
const notice = document.querySelector("#notice");
const routeTable = document.querySelector("#routes");
const number = new Intl.NumberFormat("fa-IR");

let displayedGeneration = null;
let reloadInProgress = false;
let reloadEnabled = false;
let refreshing = false;

async function data(url, options) {
    const response = await fetch(url, { cache: "no-store", ...options });
    if (!response.ok) {
        const detail = await response.json().catch(() => null);
        throw new Error(detail?.message || `HTTP ${response.status}`);
    }
    return response.json();
}

async function renderRoutes() {
    const routes = await data("api/routes");
    const rows = routes.map(route => {
        const row = document.createElement("tr");
        const targets = route.upstreams ?? [route.upstream];
        for (const value of [route.host ?? "همهٔ میزبان‌ها", route.path_prefix, targets.join("\n"), route.protocol]) {
            const cell = document.createElement("td");
            cell.dir = "auto";
            cell.textContent = value;
            row.append(cell);
        }
        return row;
    });
    routeTable.replaceChildren(...rows);
}

async function refresh() {
    if (refreshing) return;
    refreshing = true;
    try {
        const status = await data("api/status");
        document.querySelector("#listener").textContent = status.tls ? "پراکسی HTTPS فعال است" : "پراکسی HTTP فعال است";
        document.querySelector("#requests").textContent = number.format(status.metrics.requests);
        document.querySelector("#connections").textContent = number.format(status.metrics.active_connections);
        document.querySelector("#errors").textContent = number.format(status.metrics.responses[4]);
        document.querySelector("#transfers").textContent = number.format(status.metrics.transfers_active);
        document.querySelector("#stream-errors").textContent = number.format(
            status.metrics.transfers_failed + status.metrics.transfers_canceled + status.metrics.transfers_timed_out);
        document.querySelector("#generation").textContent = number.format(status.generation);
        if (displayedGeneration !== status.generation) {
            await renderRoutes();
            displayedGeneration = status.generation;
        }
        reloadEnabled = status.reload_enabled;
    } catch (error) {
        notice.textContent = `دریافت وضعیت ناموفق بود (${error.message}).`;
        reloadEnabled = false;
    } finally {
        refreshing = false;
        reload.disabled = !reloadEnabled || reloadInProgress;
    }
}

reload.addEventListener("click", async () => {
    reloadInProgress = true;
    reload.disabled = true;
    notice.textContent = "در حال اعتبارسنجی فایل تنظیمات…";
    try {
        await data("api/reload", { method: "POST", headers: { "X-RustBalancer-Reload": "1" } });
        notice.textContent = "مسیرهای جدید فعال شدند.";
        await refresh();
    } catch (error) {
        notice.textContent = `بازخوانی انجام نشد (${error.message}).`;
    } finally {
        reloadInProgress = false;
        reload.disabled = !reloadEnabled;
    }
});

void refresh();
setInterval(refresh, 3000);
