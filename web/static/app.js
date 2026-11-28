function escapeHtml(s) {
  return String(s ?? "").replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  }[c]));
}

function fmtDate(iso) {
  if (!iso) return "-";
  return new Date(iso).toLocaleString();
}

function currentFilters() {
  return {
    role: document.getElementById("f-role").value.trim(),
    location: document.getElementById("f-location").value.trim(),
    work_mode: document.getElementById("f-workmode").value,
    active_only: document.getElementById("f-active").checked,
  };
}

function qs(params) {
  const p = new URLSearchParams();
  for (const [k, v] of Object.entries(params)) {
    if (v !== "" && v !== undefined && v !== null && v !== false) p.set(k, v);
  }
  return p.toString();
}

async function loadRuns() {
  const res = await fetch("/api/runs?limit=15");
  const runs = await res.json();
  renderStats(runs[0]);
  renderRunHistory(runs);
}

function renderStats(latest) {
  const el = document.getElementById("stats");
  if (!latest) {
    el.innerHTML = `<div class="stat-card"><div class="label">Status</div><div class="value">No runs yet</div></div>`;
    return;
  }
  const statusClass = latest.error ? "error" : "ok";
  const statusText = latest.error ? "Error" : (latest.finished_at ? "OK" : "In progress");
  el.innerHTML = `
    <div class="stat-card"><div class="label">Last run</div><div class="value">${fmtDate(latest.started_at)}</div></div>
    <div class="stat-card"><div class="label">Fetched</div><div class="value">${latest.total_fetched}</div></div>
    <div class="stat-card"><div class="label">Matched</div><div class="value">${latest.total_matched}</div></div>
    <div class="stat-card"><div class="label">Status</div><div class="value ${statusClass}">${statusText}</div></div>
  `;
}

function renderRunHistory(runs) {
  const el = document.getElementById("run-history");
  if (!runs.length) {
    el.innerHTML = `<p class="empty">No runs recorded yet. Click "Run fetch now" to start one.</p>`;
    return;
  }
  el.innerHTML = runs.map((r) => {
    const pct = r.total_fetched > 0 ? Math.round((r.total_matched / r.total_fetched) * 100) : 0;
    const badge = r.error
      ? `<span class="badge error" title="${escapeHtml(r.error)}">error</span>`
      : (r.finished_at ? `<span class="badge ok">ok</span>` : `<span class="badge">running</span>`);
    return `
      <div class="run-row">
        <span>${fmtDate(r.started_at)}</span>
        <span>#${r.id}</span>
        <span class="run-bar" title="${r.total_matched} matched / ${r.total_fetched} fetched">
          <span style="width:${pct}%"></span>
        </span>
        <span>${badge}</span>
      </div>`;
  }).join("");
}

async function loadListings(filters) {
  const el = document.getElementById("listings");
  el.innerHTML = `<p class="empty">Loading…</p>`;
  const res = await fetch("/api/listings?" + qs(filters || currentFilters()));
  if (!res.ok) {
    el.innerHTML = `<p class="empty">Failed to load listings (${res.status}).</p>`;
    return;
  }
  const listings = await res.json();
  if (!listings.length) {
    el.innerHTML = `<p class="empty">No matching listings. Run a fetch, or widen your filters.</p>`;
    return;
  }
  const rows = listings.map((l) => `
    <tr>
      <td>${escapeHtml(l.company)}</td>
      <td>${escapeHtml(l.title)}</td>
      <td>${escapeHtml(l.work_mode)}</td>
      <td>${escapeHtml((l.locations || []).join(", "))}</td>
      <td>${escapeHtml((l.terms || []).join(", "))}</td>
      <td>${fmtDate(l.date_posted)}</td>
      <td>${escapeHtml(l.salary ? l.salary.raw_text : "-")}</td>
      <td><a href="${escapeHtml(l.url)}" target="_blank" rel="noopener noreferrer">apply</a></td>
    </tr>`).join("");
  el.innerHTML = `
    <table>
      <thead><tr>
        <th>Company</th><th>Title</th><th>Mode</th><th>Location</th>
        <th>Term</th><th>Posted</th><th>Salary</th><th>Link</th>
      </tr></thead>
      <tbody>${rows}</tbody>
    </table>
    <p class="muted">${listings.length} listing(s)</p>
  `;
}

document.getElementById("filter-form").addEventListener("submit", (e) => {
  e.preventDefault();
  loadListings(currentFilters());
});

document.getElementById("btn-run").addEventListener("click", async () => {
  const btn = document.getElementById("btn-run");
  const status = document.getElementById("run-status");
  btn.disabled = true;
  status.textContent = "Running fetch… this can take a few seconds (fetching ~17k listings).";
  try {
    const body = { ...currentFilters(), enrich: document.getElementById("f-enrich").checked };
    const res = await fetch("/api/run", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(body),
    });
    if (!res.ok) {
      status.textContent = `Run failed: ${await res.text()}`;
    } else {
      const data = await res.json();
      status.textContent = `Run complete: ${data.matched} listing(s) matched.`;
      await loadRuns();
      await loadListings(currentFilters());
    }
  } catch (err) {
    status.textContent = `Run failed: ${err}`;
  } finally {
    btn.disabled = false;
  }
});

loadRuns();
loadListings(currentFilters());
