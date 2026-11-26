const tauri = window.__TAURI__;
const invoke = tauri ? tauri.core.invoke : async () => {
  throw new Error("TimeGuard must run inside its desktop window.");
};

const el = (id) => document.getElementById(id);

const ui = {
  vaultBadge: el("vault-badge"),
  vaultSetup: el("vault-setup"),
  vaultUnlock: el("vault-unlock"),
  vaultOpen: el("vault-open"),
  setupPassword: el("setup-password"),
  setupPasswordConfirm: el("setup-password-confirm"),
  unlockPassword: el("unlock-password"),
  lockVault: el("lock-vault"),
  folderList: el("folder-list"),
  folderCount: el("folder-count"),
  addFolder: el("add-folder"),
  guardBadge: el("guard-badge"),
  toggleMonitor: el("toggle-monitor"),
  statusPill: el("status-pill"),
  dataDir: el("data-dir"),
  emergencyBanner: el("emergency-banner"),
  emergencyText: el("emergency-text"),
  clearEmergency: el("clear-emergency"),
  statSnapshots: el("stat-snapshots"),
  statSession: el("stat-session"),
  statVault: el("stat-vault"),
  statThreats: el("stat-threats"),
  statFolders: el("stat-folders"),
  snapshotList: el("snapshot-list"),
  snapshotFilter: el("snapshot-filter"),
  refreshTimeline: el("refresh-timeline"),
  threatList: el("threat-list"),
  refreshThreats: el("refresh-threats"),
  toast: el("toast"),
};

const state = {
  status: null,
  folders: [],
  snapshots: [],
  threats: [],
  filter: "",
};

/* --------------------------------------------------------------- helpers */

function toast(message, kind = "ok") {
  ui.toast.textContent = message;
  ui.toast.className = `toast ${kind}`;
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => ui.toast.classList.add("hidden"), 4200);
}

function formatBytes(bytes) {
  if (!bytes) return "0 بايت";
  const units = ["بايت", "ك.ب", "م.ب", "ج.ب", "ت.ب"];
  const index = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const value = bytes / Math.pow(1024, index);
  return `${value.toFixed(index === 0 ? 0 : 1)} ${units[index]}`;
}

function formatTime(ms) {
  if (!ms) return "—";
  const date = new Date(ms);
  return date.toLocaleString("ar", {
    year: "numeric",
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

async function call(command, args) {
  try {
    return await invoke(command, args);
  } catch (error) {
    const text = typeof error === "string" ? error : error?.message ?? String(error);
    toast(text, "error");
    throw error;
  }
}

/* ----------------------------------------------------------------- views */

function renderVault() {
  const status = state.status;
  if (!status) return;

  const initialized = status.initialized;
  const unlocked = status.unlocked;

  ui.vaultSetup.classList.toggle("hidden", initialized);
  ui.vaultUnlock.classList.toggle("hidden", !initialized || unlocked);
  ui.vaultOpen.classList.toggle("hidden", !unlocked);

  ui.vaultBadge.className = "badge";
  if (unlocked) {
    ui.vaultBadge.textContent = "مفتوحة";
    ui.vaultBadge.classList.add("ok");
  } else if (initialized) {
    ui.vaultBadge.textContent = "مقفلة";
    ui.vaultBadge.classList.add("warn");
  } else {
    ui.vaultBadge.textContent = "غير مهيأة";
  }
}

function renderStatus() {
  const status = state.status;
  if (!status) return;

  ui.statSnapshots.textContent = status.snapshots.toLocaleString("ar");
  ui.statSession.textContent = `${status.session_snapshots.toLocaleString("ar")} في هذه الجلسة`;
  ui.statVault.textContent = formatBytes(status.vault_bytes);
  ui.statThreats.textContent = status.threats.toLocaleString("ar");
  ui.statFolders.textContent = status.folders.toLocaleString("ar");
  ui.dataDir.textContent = status.data_dir;

  ui.emergencyBanner.classList.toggle("hidden", !status.emergency);
  if (status.emergency) {
    ui.emergencyText.textContent =
      "تم رصد تعديل جماعي عالي العشوائية. أُوقفت النسخ مؤقتاً لحماية الخزنة من ملفات تالفة.";
  }

  ui.folderCount.textContent = status.folders;
  ui.guardBadge.className = "badge";
  ui.toggleMonitor.disabled = !status.unlocked || status.folders === 0;

  if (status.emergency) {
    ui.guardBadge.textContent = "طوارئ";
    ui.guardBadge.classList.add("danger");
    ui.toggleMonitor.textContent = "إيقاف المراقبة";
    ui.statusPill.className = "status-pill danger";
    ui.statusPill.innerHTML = '<span class="dot"></span><span>هجوم محتمل — النسخ موقوفة</span>';
  } else if (status.running) {
    ui.guardBadge.textContent = "يعمل";
    ui.guardBadge.classList.add("ok");
    ui.toggleMonitor.textContent = "إيقاف المراقبة";
    ui.statusPill.className = "status-pill running";
    ui.statusPill.innerHTML = '<span class="dot"></span><span>الحماية فعّالة</span>';
  } else if (status.unlocked) {
    ui.guardBadge.textContent = "متوقف";
    ui.toggleMonitor.textContent = "بدء المراقبة";
    ui.statusPill.className = "status-pill";
    ui.statusPill.innerHTML = '<span class="dot"></span><span>جاهز للبدء</span>';
  } else {
    ui.guardBadge.textContent = "مقفل";
    ui.toggleMonitor.textContent = "بدء المراقبة";
    ui.statusPill.className = "status-pill locked";
    ui.statusPill.innerHTML = '<span class="dot"></span><span>الخزنة مقفلة</span>';
  }

  renderVault();
}

function renderFolders() {
  ui.folderList.innerHTML = "";
  if (state.folders.length === 0) {
    const empty = document.createElement("li");
    empty.className = "empty";
    empty.textContent = "لم تُضف أي مجلد بعد.";
    ui.folderList.appendChild(empty);
    return;
  }

  for (const folder of state.folders) {
    const item = document.createElement("li");

    const path = document.createElement("span");
    path.className = "folder-path";
    path.textContent = folder.path;
    path.title = folder.path;

    const remove = document.createElement("button");
    remove.className = "icon-btn";
    remove.type = "button";
    remove.title = "إزالة المجلد";
    remove.textContent = "✕";
    remove.addEventListener("click", async () => {
      if (!confirm(`إزالة المراقبة عن هذا المجلد؟\n${folder.path}`)) return;
      await call("remove_folder", { id: folder.id });
      await refreshAll();
      toast("تمت إزالة المجلد.", "ok");
    });

    item.append(path, remove);
    ui.folderList.appendChild(item);
  }
}

function renderSnapshots() {
  ui.snapshotList.innerHTML = "";
  if (state.snapshots.length === 0) {
    const empty = document.createElement("p");
    empty.className = "empty";
    empty.textContent = state.filter
      ? "لا توجد نسخ تطابق بحثك."
      : "لا توجد نسخ بعد. أضف مجلداً وابدأ المراقبة.";
    ui.snapshotList.appendChild(empty);
    return;
  }

  for (const snap of state.snapshots) {
    const row = document.createElement("article");
    row.className = "snapshot";

    const name = document.createElement("div");
    name.className = "snapshot-name";
    const nameText = document.createElement("span");
    nameText.className = "name";
    nameText.textContent = snap.file_name;
    nameText.title = snap.file_path;
    const chip = document.createElement("span");
    chip.className = "version-chip";
    chip.textContent = `نسخة ${snap.version}`;
    name.append(nameText, chip);

    const path = document.createElement("div");
    path.className = "snapshot-path";
    path.textContent = snap.file_path;

    const meta = document.createElement("div");
    meta.className = "snapshot-meta";

    const size = document.createElement("span");
    size.className = "snapshot-time";
    size.textContent = formatBytes(snap.size);

    const time = document.createElement("span");
    time.className = "snapshot-time";
    time.textContent = formatTime(snap.created_at);

    const restore = document.createElement("button");
    restore.className = "btn ghost small";
    restore.type = "button";
    restore.textContent = "استرجاع";
    restore.addEventListener("click", async () => {
      if (!confirm(`استرجاع هذه النسخة فوق الملف الحالي؟\n${snap.file_path}`)) return;
      restore.disabled = true;
      restore.textContent = "جارٍ…";
      try {
        const result = await call("restore_snapshot", { id: snap.id });
        toast(`تم استرجاع الملف: ${result.path}`, "ok");
        await Promise.all([refreshTimeline(), refreshStatus()]).catch(() => {});
      } finally {
        restore.disabled = false;
        restore.textContent = "استرجاع";
      }
    });

    meta.append(size, time, restore);
    row.append(name, path, meta);
    ui.snapshotList.appendChild(row);
  }
}

function renderThreats() {
  ui.threatList.innerHTML = "";
  if (state.threats.length === 0) {
    const empty = document.createElement("li");
    empty.className = "empty";
    empty.textContent = "لم يُرصد أي نشاط مشبوه.";
    ui.threatList.appendChild(empty);
    return;
  }

  for (const threat of state.threats) {
    const item = document.createElement("li");
    const time = document.createElement("span");
    time.className = "threat-time";
    time.textContent = formatTime(threat.created_at);
    const detail = document.createElement("span");
    detail.textContent = `${threat.detail} — ${threat.files_modified} ملفات.`;
    item.append(time, detail);
    ui.threatList.appendChild(item);
  }
}

/* -------------------------------------------------------------- loading */

async function refreshStatus() {
  try {
    state.status = await invoke("engine_status");
    renderStatus();
  } catch (error) {
    console.error(error);
  }
}

async function refreshFolders() {
  state.folders = await call("list_folders");
  renderFolders();
}

async function refreshTimeline() {
  const filter = state.filter;
  state.snapshots = await call("list_snapshots", { limit: 300, filter });
  renderSnapshots();
}

async function refreshThreats() {
  state.threats = await call("list_threats", { limit: 50 });
  renderThreats();
}

async function refreshAll() {
  await refreshStatus();
  await Promise.all([refreshFolders(), refreshTimeline(), refreshThreats()]);
  renderStatus();
}

/* ---------------------------------------------------------------- events */

ui.vaultSetup.addEventListener("submit", async (event) => {
  event.preventDefault();
  const password = ui.setupPassword.value;
  if (password !== ui.setupPasswordConfirm.value) {
    toast("كلمتا السر غير متطابقتين.", "error");
    return;
  }
  await call("initialize_vault", { password });
  ui.setupPassword.value = "";
  ui.setupPasswordConfirm.value = "";
  toast("تم إنشاء الخزنة المشفرة.", "ok");
  await refreshAll();
});

ui.vaultUnlock.addEventListener("submit", async (event) => {
  event.preventDefault();
  await call("unlock_vault", { password: ui.unlockPassword.value });
  ui.unlockPassword.value = "";
  toast("تم فتح الخزنة.", "ok");
  await refreshAll();
});

ui.lockVault.addEventListener("click", async () => {
  await call("lock_vault");
  toast("تم قفل الخزنة وإيقاف المراقبة.", "ok");
  await refreshAll();
});

ui.addFolder.addEventListener("click", async () => {
  try {
    const folder = await call("pick_folder");
    if (!folder) return;
    await call("add_folder", { path: folder });
    await refreshAll();
    toast("تمت إضافة المجلد إلى المراقبة.", "ok");
  } catch (error) {
    /* error already surfaced by call() */
  }
});

ui.toggleMonitor.addEventListener("click", async () => {
  if (state.status?.running) {
    await call("stop_monitoring");
    toast("تم إيقاف المراقبة.", "ok");
  } else {
    await call("start_monitoring");
    toast("بدأ الحارس بمراقبة مجلداتك.", "ok");
  }
  await refreshAll();
});

ui.clearEmergency.addEventListener("click", async () => {
  await call("clear_emergency");
  toast("تم استئناف النسخ الاحتياطي.", "ok");
  await refreshAll();
});

ui.refreshTimeline.addEventListener("click", () => refreshTimeline());
ui.refreshThreats.addEventListener("click", () => refreshThreats());

let filterTimer;
ui.snapshotFilter.addEventListener("input", (event) => {
  state.filter = event.target.value;
  clearTimeout(filterTimer);
  filterTimer = setTimeout(() => refreshTimeline().catch(() => {}), 250);
});

/* --------------------------------------------------------------- startup */

document.addEventListener("DOMContentLoaded", async () => {
  await refreshAll();
  setInterval(refreshStatus, 2000);
  setInterval(() => {
    refreshTimeline().catch(() => {});
  }, 8000);
  setInterval(() => {
    refreshThreats().catch(() => {});
  }, 8000);
});
