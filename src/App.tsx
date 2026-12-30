import React, { Suspense, lazy, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { AnimatePresence, motion } from "framer-motion";
import { Toaster, toast } from "sonner";
import {
  Box,
  Coffee,
  Copy,
  Download,
  ExternalLink,
  FolderOpen,
  Layers,
  LogOut,
  Package,
  Play,
  Plus,
  RefreshCw,
  Search,
  Settings as SettingsIcon,
  Terminal,
  Trash2,
  User,
  X,
} from "lucide-react";
import { AnimatedNumber } from "./components/AnimatedNumber";
import { LanternHero } from "./components/LanternHero";
import { ModsPanel } from "./components/ModsPanel";

const SkinViewer = lazy(() =>
  import("./components/SkinViewer").then((m) => ({ default: m.SkinViewer }))
);

function requiredJavaMajor(mcVersion: string): number {
  const parts = mcVersion.split(".").map((s) => parseInt(s, 10) || 0);
  const major = parts[0] ?? 1;
  const minor = parts[1] ?? 0;
  const patch = parts[2] ?? 0;
  if (major >= 25) return 21;
  if (major === 1) {
    if (minor <= 16) return 8;
    if (minor <= 19 || (minor === 20 && patch <= 4)) return 17;
  }
  return 21;
}
import type {
  AppTab,
  AuthAccount,
  BootstrapData,
  DeviceCodePrompt,
  DownloadProgress,
  Instance,
  JavaRuntime,
  Loader,
  Settings,
  VersionSummary,
} from "./types";

const TABS: { id: AppTab; label: string; icon: React.FC<{ className?: string }> }[] = [
  { id: "instances", label: "Instances", icon: Box },
  { id: "mods", label: "Mods", icon: Package },
  { id: "versions", label: "Versions", icon: Layers },
  { id: "java", label: "Java", icon: Coffee },
  { id: "account", label: "Account", icon: User },
  { id: "console", label: "Console", icon: Terminal },
  { id: "settings", label: "Settings", icon: SettingsIcon },
];

const LOADERS: Loader[] = ["Vanilla", "Fabric", "NeoForge", "Forge"];

const LOADER_THEME: Record<
  Loader,
  {
    name: string;
    accent: string;
    top: string;
    body: string;
    badgeBg: string;
    heroBg: string;
    borderHover: string;
  }
> = {
  Vanilla: {
    name: "Grass",
    accent: "#46c959",
    top: "#52d464",
    body: "#6e4c30",
    badgeBg: "rgba(70, 201, 89, 0.14)",
    heroBg:
      "linear-gradient(125deg, rgba(46, 125, 58, 0.34) 0%, rgba(23, 27, 23, 0.96) 58%, rgba(125, 86, 56, 0.18) 100%)",
    borderHover: "rgba(70, 201, 89, 0.42)",
  },
  Fabric: {
    name: "Gold",
    accent: "#f0b429",
    top: "#f6c954",
    body: "#574832",
    badgeBg: "rgba(240, 180, 41, 0.14)",
    heroBg:
      "linear-gradient(125deg, rgba(168, 120, 22, 0.32) 0%, rgba(23, 27, 23, 0.96) 60%, rgba(110, 82, 42, 0.2) 100%)",
    borderHover: "rgba(240, 180, 41, 0.42)",
  },
  NeoForge: {
    name: "Diamond",
    accent: "#38c5e8",
    top: "#62daf5",
    body: "#284b5c",
    badgeBg: "rgba(56, 197, 232, 0.14)",
    heroBg:
      "linear-gradient(125deg, rgba(28, 118, 148, 0.34) 0%, rgba(23, 27, 23, 0.96) 60%, rgba(40, 75, 92, 0.22) 100%)",
    borderHover: "rgba(56, 197, 232, 0.42)",
  },
  Forge: {
    name: "Amethyst",
    accent: "#b07cf0",
    top: "#c49cf6",
    body: "#3d2d52",
    badgeBg: "rgba(176, 124, 240, 0.14)",
    heroBg:
      "linear-gradient(125deg, rgba(108, 62, 168, 0.34) 0%, rgba(23, 27, 23, 0.96) 60%, rgba(61, 45, 82, 0.22) 100%)",
    borderHover: "rgba(176, 124, 240, 0.42)",
  },
};

export default function App() {
  const [tab, setTab] = useState<AppTab>("instances");
  const [search, setSearch] = useState("");
  const searchRef = useRef<HTMLInputElement>(null);

  const [instances, setInstances] = useState<Instance[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [settings, setSettings] = useState<Settings>({
    username: "Steve",
    default_ram_mb: 4096,
    show_snapshots: false,
    close_on_launch: false,
    selected_java: null,
    azure_client_id: "",
  });
  const [javaRuntimes, setJavaRuntimes] = useState<JavaRuntime[]>([]);
  const [cachedVersions, setCachedVersions] = useState<string[]>([]);
  const [versions, setVersions] = useState<VersionSummary[]>([]);
  const [versionsLoading, setVersionsLoading] = useState(true);
  const [dataDir, setDataDir] = useState("");

  const [account, setAccount] = useState<AuthAccount | null>(null);
  const [authBusy, setAuthBusy] = useState(false);
  const [authPrompt, setAuthPrompt] = useState<DeviceCodePrompt | null>(null);
  const [authError, setAuthError] = useState<string | null>(null);

  const [runningPid, setRunningPid] = useState<number | null>(null);
  const [download, setDownload] = useState<DownloadProgress | null>(null);
  const [status, setStatus] = useState("Ready");
  const [logs, setLogs] = useState<string[]>(["[Minecrust] Ready"]);
  const logEndRef = useRef<HTMLDivElement>(null);

  const [showNew, setShowNew] = useState(false);
  const [newName, setNewName] = useState("");
  const [newVersion, setNewVersion] = useState("1.21.4");
  const [newLoader, setNewLoader] = useState<Loader>("Vanilla");
  const [newRam, setNewRam] = useState(4096);

  const [ctxMenu, setCtxMenu] = useState<{
    x: number;
    y: number;
    instance: Instance;
  } | null>(null);

  const [updateInfo, setUpdateInfo] = useState<{
    current: string;
    latest: string;
    url: string;
    has_update: boolean;
  } | null>(null);
  const [draggingPack, setDraggingPack] = useState(false);
  const [offlineSkin, setOfflineSkin] = useState<string | null>(null);
  const skinInputRef = useRef<HTMLInputElement>(null);

  const selected = useMemo(
    () => instances.find((i) => i.id === selectedId) ?? instances[0] ?? null,
    [instances, selectedId]
  );

  useEffect(() => {
    invoke<BootstrapData>("bootstrap").then((data) => {
      setInstances(data.instances);
      setSelectedId(data.instances[0]?.id ?? null);
      setSettings(data.settings);
      setNewRam(data.settings.default_ram_mb);
      setJavaRuntimes(data.java_runtimes);
      setCachedVersions(data.cached_versions);
      setAccount(data.account);
      setDataDir(data.data_dir);
      const firstJava = data.java_runtimes[0];
      if (firstJava) {
        setLogs((prev) => [
          ...prev,
          `[Minecrust] Detected ${firstJava.vendor} ${firstJava.version}`,
        ]);
      }
    });

    loadManifest();

    invoke<string | null>("load_offline_skin")
      .then((s) => {
        if (s) setOfflineSkin(s);
      })
      .catch(() => {});

    invoke<{
      current: string;
      latest: string;
      url: string;
      has_update: boolean;
    }>("check_for_update")
      .then((info) => {
        if (info.has_update) setUpdateInfo(info);
      })
      .catch(() => {});

    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        searchRef.current?.focus();
      }
      if (e.key === "Escape") {
        setShowNew(false);
        setCtxMenu(null);
      }
    };
    const closeMenu = () => setCtxMenu(null);
    window.addEventListener("keydown", onKey);
    window.addEventListener("click", closeMenu);

    const unsubs = [
      listen<DownloadProgress>("download-progress", (e) => {
        setDownload(e.payload);
        setStatus(`${e.payload.stage} (${e.payload.done}/${e.payload.total})`);
      }),
      listen<string>("game-log", (e) => {
        setLogs((prev) => [...prev.slice(-799), e.payload]);
      }),
      listen<number>("game-started", (e) => {
        setDownload(null);
        setRunningPid(e.payload);
        setStatus(`Running (PID ${e.payload})`);
        toast.success(`Minecraft started (PID ${e.payload})`);
      }),
      listen<number | null>("game-exited", (e) => {
        setDownload(null);
        setRunningPid(null);
        const msg =
          e.payload === 0
            ? "Exited cleanly"
            : e.payload != null
              ? `Exited with code ${e.payload}`
              : "Stopped";
        setStatus(msg);
        if (e.payload && e.payload !== 0) {
          toast.error(msg);
        }
      }),
      listen<string>("game-failed", (e) => {
        setDownload(null);
        setRunningPid(null);
        setStatus(`Error: ${e.payload}`);
        setLogs((prev) => [...prev.slice(-799), `[ERROR] ${e.payload}`]);
        toast.error(e.payload);
      }),
      listen<{ paths?: string[] }>("tauri://drag-enter", () => setDraggingPack(true)),
      listen("tauri://drag-leave", () => setDraggingPack(false)),
      listen<{ paths?: string[] }>("tauri://drag-drop", async (e) => {
        setDraggingPack(false);
        const mrpack = e.payload?.paths?.find((p) => p.toLowerCase().endsWith(".mrpack"));
        if (!mrpack) {
          toast.error("Drop a .mrpack modpack file to import it");
          return;
        }
        setStatus("Importing local modpack...");
        try {
          const [created, all] = await invoke<[Instance, Instance[]]>("import_local_mrpack", {
            path: mrpack,
          });
          setInstances(all);
          setSelectedId(created.id);
          setTab("instances");
          setStatus(`Imported ${created.name}`);
          toast.success(`Imported "${created.name}" (${created.loader} ${created.version_id})`);
        } catch (err) {
          setStatus(`Import failed: ${String(err)}`);
          toast.error(String(err));
        } finally {
          setDownload(null);
        }
      }),
    ];

    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("click", closeMenu);
      unsubs.forEach((p) => p.then((u) => u()));
    };
  }, []);

  useEffect(() => {
    logEndRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [logs, tab]);

  async function loadManifest() {
    setVersionsLoading(true);
    try {
      const list = await invoke<VersionSummary[]>("get_versions");
      setVersions(list);
      const firstRelease = list.find((v) => v.type === "release");
      if (firstRelease) {
        setNewVersion(firstRelease.id);
        const synced = await invoke<Instance[]>("sync_latest_instance", {
          latestVersion: firstRelease.id,
        });
        setInstances(synced);
        setSelectedId((prev) => prev ?? synced[0]?.id ?? null);
      }
      setStatus(`${list.length} versions ready`);
    } catch (err) {
      setStatus(`Manifest error: ${String(err)}`);
    } finally {
      setVersionsLoading(false);
    }
  }

  async function handleLaunch(target?: Instance) {
    const inst = target ?? selected;
    if (!inst || runningPid != null || download != null) return;
    setSelectedId(inst.id);
    setTab("console");
    setStatus(`Launching ${inst.name}`);
    try {
      await invoke("launch_instance", { instanceId: inst.id });
    } catch (err) {
      setStatus(`Error: ${String(err)}`);
      setLogs((prev) => [...prev, `[ERROR] ${String(err)}`]);
    }
  }

  async function handleDuplicate(id: string) {
    try {
      const list = await invoke<Instance[]>("duplicate_instance", { id });
      setInstances(list);
      setSelectedId(list[0]?.id ?? null);
      toast.success("Instance duplicated");
      setStatus("Instance duplicated");
    } catch (err) {
      toast.error(String(err));
    }
  }

  async function handleCreateInstance(e: React.FormEvent) {
    e.preventDefault();
    const list = await invoke<Instance[]>("create_instance", {
      name: newName,
      versionId: newVersion,
      loader: newLoader,
      ramMb: newRam,
    });
    setInstances(list);
    setSelectedId(list[0]?.id ?? null);
    setNewName("");
    setShowNew(false);
    setStatus("Instance created");
    toast.success(`Created ${newName.trim() || `Minecraft ${newVersion}`}`);
  }

  async function handleUpdateSelected(patch: Partial<Instance>) {
    if (!selected) return;
    const updated = { ...selected, ...patch };
    setInstances((prev) => prev.map((i) => (i.id === updated.id ? updated : i)));
    await invoke("update_instance", { instance: updated });
  }

  async function handleDelete(id: string) {
    try {
      const list = await invoke<Instance[]>("delete_instance", { id });
      setInstances(list);
      if (selectedId === id) setSelectedId(list[0]?.id ?? null);
      setStatus("Instance deleted");
      toast.success("Instance deleted");
    } catch (err) {
      setStatus(String(err));
      toast.error(String(err));
    }
  }

  async function handleDownloadVersion(v: VersionSummary) {
    if (download != null) return;
    setStatus(`Downloading ${v.id}`);
    setDownload({ stage: `Downloading ${v.id}`, done: 0, total: 1, current_file: v.id });
    try {
      const cached = await invoke<string[]>("download_version", { id: v.id, url: v.url });
      setCachedVersions(cached);
      setStatus(`Installed ${v.id}`);
      toast.success(`Installed Minecraft ${v.id}`);
    } catch (err) {
      setStatus(`Download failed: ${String(err)}`);
      toast.error(`Download failed: ${String(err)}`);
    } finally {
      setDownload(null);
    }
  }

  async function handleSaveSettings() {
    await invoke("save_app_settings", { settings });
    setStatus("Settings saved");
    toast.success("Settings saved");
  }

  function handleCopyLogs() {
    navigator.clipboard.writeText(logs.join("\n"));
    toast.success("Logs copied to clipboard");
  }

  async function handleInstallJava(major: number) {
    if (download != null) return;
    setDownload({
      stage: `Installing Temurin JDK ${major}`,
      done: 0,
      total: 100,
      current_file: `OpenJDK ${major} (Adoptium)`,
    });
    try {
      const list = await invoke<JavaRuntime[]>("install_java", { major });
      setJavaRuntimes(list);
      toast.success(`Installed Eclipse Temurin JDK ${major}`);
      setStatus(`Installed JDK ${major}`);
    } catch (err) {
      toast.error(String(err));
      setStatus(`Java install failed: ${String(err)}`);
    } finally {
      setDownload(null);
    }
  }

  async function handleMsSignIn() {
    setAuthBusy(true);
    setAuthError(null);
    setAuthPrompt(null);
    try {
      const prompt = await invoke<DeviceCodePrompt>("ms_start_device_code", {
        clientId: settings.azure_client_id,
      });
      setAuthPrompt(prompt);
      setStatus(`Enter code ${prompt.user_code}`);
      const acc = await invoke<AuthAccount>("ms_complete_login", {
        clientId: settings.azure_client_id,
        prompt,
      });
      setAccount(acc);
      setAuthPrompt(null);
      setStatus(`Signed in as ${acc.username}`);
    } catch (err) {
      setAuthError(String(err));
      setStatus("Sign-in failed");
    } finally {
      setAuthBusy(false);
    }
  }

  async function handleSignOut() {
    await invoke("ms_sign_out");
    setAccount(null);
    setAuthPrompt(null);
    setAuthError(null);
    setStatus("Signed out");
  }

  const filteredInstances = useMemo(() => {
    const q = search.trim().toLowerCase();
    return instances.filter(
      (i) =>
        !q ||
        i.name.toLowerCase().includes(q) ||
        i.version_id.toLowerCase().includes(q) ||
        i.loader.toLowerCase().includes(q)
    );
  }, [instances, search]);

  const filteredVersions = useMemo(() => {
    const q = search.trim().toLowerCase();
    return versions
      .filter(
        (v) =>
          (settings.show_snapshots || v.type === "release") &&
          (!q || v.id.toLowerCase().includes(q))
      )
      .slice(0, 80);
  }, [versions, settings.show_snapshots, search]);

  const latestRelease = useMemo(
    () => versions.find((v) => v.type === "release") ?? null,
    [versions]
  );

  const selectedTheme = selected ? LOADER_THEME[selected.loader] : LOADER_THEME.Vanilla;

  return (
    <div className="flex h-screen flex-col bg-[#0f110f] text-[#f0f2ee] select-none">
      <Toaster
        position="bottom-right"
        theme="dark"
        toastOptions={{
          style: {
            background: "#171b17",
            border: "1px solid rgba(255,255,255,0.12)",
            color: "#f0f2ee",
          },
        }}
      />
      {/* Top navigation bar */}
      <header className="flex h-14 shrink-0 items-center justify-between border-b border-white/[0.08] bg-[#131613] px-5">
        <div className="flex items-center gap-6">
          <div className="flex items-center gap-2.5">
            <BlockIcon loader="Vanilla" size={24} />
            <span className="text-[15px] font-semibold tracking-tight text-[#f0f2ee]">
              Minecrust
            </span>
          </div>

          <nav className="flex items-center gap-1" aria-label="Primary">
            {TABS.map(({ id, label, icon: Icon }) => {
              const active = tab === id;
              return (
                <button
                  key={id}
                  onClick={() => setTab(id)}
                  className={`relative flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-[13px] transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[#46c959] ${
                    active
                      ? "text-[#f0f2ee]"
                      : "text-[#a8b0a4] hover:bg-[#1f241f] hover:text-[#f0f2ee]"
                  }`}
                >
                  {active && (
                    <motion.span
                      layoutId="nav-pill"
                      transition={{ type: "spring", stiffness: 520, damping: 36 }}
                      className="absolute inset-0 rounded-lg border border-white/[0.09] bg-[#252b25]"
                    />
                  )}
                  <Icon
                    className={`relative z-10 h-3.5 w-3.5 stroke-[1.7] ${
                      active ? "text-[#46c959]" : ""
                    }`}
                  />
                  <span className="relative z-10">{label}</span>
                </button>
              );
            })}
          </nav>
        </div>

        <div className="flex items-center gap-2.5">
          <div className="relative">
            <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[#6f776b]" />
            <input
              ref={searchRef}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search"
              className="h-8 w-52 rounded-lg border border-white/[0.08] bg-[#0f110f] pl-8 pr-14 text-[13px] text-[#f0f2ee] placeholder-[#6f776b] transition-colors hover:border-white/[0.16] focus:border-[#46c959]/60 focus:outline-none"
            />
            <kbd className="pointer-events-none absolute right-2 top-1/2 -translate-y-1/2 rounded border border-white/[0.08] bg-[#171b17] px-1.5 py-0.5 text-[10px] text-[#6f776b]">
              Ctrl K
            </kbd>
          </div>
          <motion.button
            whileHover={{ y: -1 }}
            whileTap={{ scale: 0.96 }}
            onClick={() => setShowNew(true)}
            className="flex h-8 items-center gap-1.5 rounded-lg bg-[#f0f2ee] px-3 text-[12px] font-semibold text-[#0f110f] transition-colors hover:bg-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#46c959]"
          >
            <Plus className="h-3.5 w-3.5 stroke-[2.2]" />
            New instance
          </motion.button>
        </div>
      </header>

      {/* Main two-pane workspace */}
      <main className="flex min-h-0 flex-1 overflow-hidden">
        <div className="flex min-w-0 flex-1 flex-col overflow-hidden px-6 py-5">
          <AnimatePresence mode="wait">
            <motion.div
              key={tab}
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -6 }}
              transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
              className="flex min-h-0 flex-1 flex-col"
            >
              {tab === "instances" && (
                <div className="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto pr-1">
                  {/* Adaptive Minecraft Lantern Hero */}
                  {selected && (
                    <LanternHero
                      key={selected.id}
                      name={selected.name}
                      loader={selected.loader}
                      versionId={selected.version_id}
                      notes={selected.notes}
                      ramMb={selected.ram_mb}
                      accent={selectedTheme.accent}
                      badgeBg={selectedTheme.badgeBg}
                      isLatest={Boolean(latestRelease && selected.version_id === latestRelease.id)}
                      isRunning={runningPid != null}
                      isBusy={runningPid != null || download != null}
                      blockIcon={<BlockIcon loader={selected.loader} size={68} />}
                      onPlay={() => handleLaunch()}
                    />
                  )}

                  {/* Latest Minecraft Release callout right on Home */}
                  {latestRelease && (
                    <div className="flex shrink-0 items-center justify-between rounded-xl border border-white/[0.08] bg-[#131613] px-4 py-3">
                      <div className="flex items-center gap-3">
                        <span className="rounded-md bg-[#46c959]/15 px-2 py-0.5 text-[11px] font-medium text-[#46c959]">
                          Latest release
                        </span>
                        <span className="tabular text-[14px] font-semibold text-[#f0f2ee]">
                          Minecraft {latestRelease.id}
                        </span>
                        <span className="tabular text-[12px] text-[#6f776b]">
                          Released {latestRelease.releaseTime.split("T")[0]}
                        </span>
                      </div>
                      <button
                        onClick={() => {
                          const existing = instances.find((i) => i.version_id === latestRelease.id);
                          if (existing) {
                            setSelectedId(existing.id);
                            toast.success(`Selected ${existing.name}`);
                          } else {
                            setNewVersion(latestRelease.id);
                            setNewName(`Minecraft ${latestRelease.id}`);
                            setNewLoader("Vanilla");
                            setShowNew(true);
                          }
                        }}
                        className="rounded-lg border border-white/[0.1] bg-[#1f241f] px-3 py-1 text-[12px] font-medium text-[#f0f2ee] transition-colors hover:border-[#46c959]/50 hover:text-[#46c959]"
                      >
                        {instances.some((i) => i.version_id === latestRelease.id)
                          ? "Select"
                          : "Create instance"}
                      </button>
                    </div>
                  )}

                  {/* Staggered Instance Cards Grid */}
                  <div>
                    <div className="mb-3 flex items-baseline gap-2">
                      <h2 className="text-[14px] font-medium text-[#f0f2ee]">Your instances</h2>
                      <span className="tabular text-[12px] text-[#6f776b]">
                        {filteredInstances.length}
                      </span>
                    </div>

                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
                      {filteredInstances.map((inst, idx) => {
                        const active = selected?.id === inst.id;
                        const installed = cachedVersions.includes(inst.version_id);
                        const lt = LOADER_THEME[inst.loader];

                        return (
                          <motion.button
                            key={inst.id}
                            layout
                            initial={{ opacity: 0, y: 10 }}
                            animate={{ opacity: 1, y: 0 }}
                            transition={{
                              duration: 0.2,
                              delay: idx * 0.04,
                              ease: [0.22, 1, 0.36, 1],
                            }}
                            whileHover={{ y: -2 }}
                            whileTap={{ scale: 0.985 }}
                            onClick={() => setSelectedId(inst.id)}
                            onContextMenu={(e) => {
                              e.preventDefault();
                              setSelectedId(inst.id);
                              setCtxMenu({ x: e.clientX, y: e.clientY, instance: inst });
                            }}
                            style={{
                              borderColor: active ? lt.accent : "rgba(255,255,255,0.08)",
                            }}
                            className={`group relative flex flex-col gap-3 rounded-xl border p-4 text-left transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#46c959] ${
                              active ? "bg-[#1f241f]" : "bg-[#171b17] hover:bg-[#1c211c]"
                            }`}
                          >
                            <div className="flex items-start justify-between gap-3">
                              <BlockIcon loader={inst.loader} size={40} />
                              <span
                                style={{
                                  color: installed ? "#46c959" : "#6f776b",
                                  backgroundColor: installed
                                    ? "rgba(70, 201, 89, 0.12)"
                                    : "rgba(255,255,255,0.04)",
                                }}
                                className="rounded-md px-2 py-0.5 text-[11px]"
                              >
                                {installed ? "Ready" : "Download"}
                              </span>
                            </div>

                            <div>
                              <div className="truncate text-[14px] font-semibold text-[#f0f2ee]">
                                {inst.name}
                              </div>
                              <div className="mt-0.5 flex items-center gap-2 text-[12px]">
                                <span style={{ color: lt.accent }}>{inst.loader}</span>
                                <span className="tabular text-[#6f776b]">{inst.version_id}</span>
                              </div>
                            </div>

                            <div className="flex items-center justify-between border-t border-white/[0.06] pt-2.5 text-[11px] text-[#6f776b]">
                              <span className="tabular">{inst.ram_mb} MB RAM</span>
                              <span>{inst.last_played ?? "Never played"}</span>
                            </div>
                          </motion.button>
                        );
                      })}

                      {/* Create new card slot */}
                      <motion.button
                        whileHover={{ y: -2 }}
                        whileTap={{ scale: 0.985 }}
                        onClick={() => setShowNew(true)}
                        className="flex min-h-[144px] flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-white/[0.12] bg-[#131613]/60 text-[13px] text-[#a8b0a4] transition-colors hover:border-[#46c959]/50 hover:bg-[#171b17] hover:text-[#f0f2ee]"
                      >
                        <Plus className="h-5 w-5 text-[#46c959]" />
                        <span>New instance</span>
                      </motion.button>
                    </div>
                  </div>
                </div>
              )}

              {tab === "mods" && (
                <ModsPanel
                  instance={selected}
                  onModpackInstalled={(created, all) => {
                    setInstances(all);
                    setSelectedId(created.id);
                    setTab("instances");
                    setStatus(`Installed ${created.name}`);
                  }}
                />
              )}

              {tab === "versions" && (
                <>
                  <div className="mb-3 flex items-center justify-between">
                    <h1 className="text-[16px] font-semibold text-[#f0f2ee]">
                      {versionsLoading
                        ? "Loading versions"
                        : `Versions (${filteredVersions.length})`}
                    </h1>
                    <div className="flex items-center gap-2">
                      <button
                        onClick={async () => {
                          const next = { ...settings, show_snapshots: !settings.show_snapshots };
                          setSettings(next);
                          await invoke("save_app_settings", { settings: next });
                        }}
                        className="rounded-lg border border-white/[0.08] bg-[#1f241f] px-3 py-1.5 text-[12px] text-[#f0f2ee] transition-colors hover:bg-[#252b25]"
                      >
                        {settings.show_snapshots ? "Hide snapshots" : "Show snapshots"}
                      </button>
                      <button
                        onClick={loadManifest}
                        className="flex items-center gap-1.5 rounded-lg border border-white/[0.08] bg-[#1f241f] px-3 py-1.5 text-[12px] text-[#f0f2ee] transition-colors hover:bg-[#252b25]"
                      >
                        <RefreshCw className="h-3 w-3" />
                        Refresh
                      </button>
                    </div>
                  </div>
                  <div className="flex-1 overflow-y-auto border-t border-white/[0.08]">
                    {filteredVersions.map((v) => {
                      const installed = cachedVersions.includes(v.id);
                      const date = v.releaseTime.split("T")[0];
                      const isRelease = v.type === "release";
                      return (
                        <div
                          key={v.id}
                          className="grid grid-cols-[120px_110px_1fr_auto] items-center border-b border-white/[0.06] px-2 py-2.5 text-[13px] transition-colors hover:bg-[#171b17]"
                        >
                          <span className="tabular font-medium text-[#f0f2ee]">{v.id}</span>
                          <span
                            className={`text-[12px] ${
                              isRelease ? "text-[#46c959]" : "text-[#f0b429]"
                            }`}
                          >
                            {v.type}
                          </span>
                          <span className="tabular text-[12px] text-[#6f776b]">{date}</span>
                          {installed ? (
                            <span className="rounded-md border border-[#46c959]/40 bg-[#46c959]/10 px-2.5 py-0.5 text-[12px] text-[#46c959]">
                              Installed
                            </span>
                          ) : (
                            <motion.button
                              whileTap={{ scale: 0.95 }}
                              onClick={() => handleDownloadVersion(v)}
                              disabled={download != null}
                              className="flex items-center gap-1 rounded-lg border border-white/[0.08] bg-[#1f241f] px-2.5 py-1 text-[12px] text-[#f0f2ee] transition-colors hover:border-[#38c5e8]/50 hover:text-[#38c5e8] disabled:opacity-40"
                            >
                              <Download className="h-3 w-3" />
                              Download
                            </motion.button>
                          )}
                        </div>
                      );
                    })}
                  </div>
                </>
              )}

              {tab === "java" && (
                <>
                  <div className="mb-3 flex items-center justify-between">
                    <div className="flex items-baseline gap-2">
                      <h1 className="text-[16px] font-semibold text-[#f0f2ee]">Java runtimes</h1>
                      <span className="tabular text-[13px] text-[#6f776b]">
                        {javaRuntimes.length}
                      </span>
                    </div>
                    <div className="flex items-center gap-2">
                      {[8, 17, 21].map((ver) => (
                        <button
                          key={ver}
                          onClick={() => handleInstallJava(ver)}
                          disabled={download != null}
                          className="flex items-center gap-1 rounded-lg border border-white/[0.08] bg-[#1f241f] px-2.5 py-1.5 text-[12px] text-[#f0f2ee] transition-colors hover:border-[#38c5e8]/50 hover:text-[#38c5e8] disabled:opacity-40"
                        >
                          <Download className="h-3 w-3" />
                          JDK {ver}
                        </button>
                      ))}
                      <button
                        onClick={async () => {
                          const list = await invoke<JavaRuntime[]>("rescan_java");
                          setJavaRuntimes(list);
                          toast.success(`Found ${list.length} Java runtime(s)`);
                          setStatus(`Found ${list.length} Java runtime(s)`);
                        }}
                        className="flex items-center gap-1.5 rounded-lg border border-white/[0.08] bg-[#1f241f] px-3 py-1.5 text-[12px] text-[#f0f2ee] hover:bg-[#252b25]"
                      >
                        <RefreshCw className="h-3 w-3" />
                        Rescan
                      </button>
                    </div>
                  </div>
                  <div className="flex-1 overflow-y-auto border-t border-white/[0.08]">
                    {javaRuntimes.map((rt) => (
                      <div key={rt.path} className="border-b border-white/[0.06] py-3">
                        <div className="flex items-center gap-2.5">
                          <kbd className="tabular rounded-md border border-[#38c5e8]/35 bg-[#38c5e8]/10 px-2 py-0.5 text-[11px] font-medium text-[#38c5e8]">
                            JDK {rt.major}
                          </kbd>
                          <span className="text-[13px] font-medium text-[#f0f2ee]">{rt.vendor}</span>
                          <span className="ml-auto tabular text-[12px] text-[#a8b0a4]">
                            {rt.version}
                          </span>
                        </div>
                        <p className="mt-1 select-text truncate font-mono text-[11px] text-[#6f776b]">
                          {rt.path}
                        </p>
                      </div>
                    ))}
                  </div>
                </>
              )}

              {tab === "account" && (
                <div className="grid max-w-4xl grid-cols-1 gap-6 md:grid-cols-[minmax(0,1fr)_260px]">
                  <div className="space-y-5">
                    <div className="flex items-center justify-between border-b border-white/[0.08] pb-3">
                      <h1 className="text-[16px] font-semibold text-[#f0f2ee]">Account</h1>
                      <span
                        className={`rounded-md px-2 py-0.5 text-[12px] ${
                          account
                            ? "border border-[#46c959]/40 bg-[#46c959]/10 text-[#46c959]"
                            : "border border-white/[0.08] bg-[#171b17] text-[#a8b0a4]"
                        }`}
                      >
                        {account ? "Online" : "Offline"}
                      </span>
                    </div>

                    {account ? (
                      <div className="space-y-2">
                        <div className="text-[20px] font-semibold">{account.username}</div>
                        <div className="select-text font-mono text-[12px] text-[#6f776b]">
                          {account.uuid}
                        </div>
                        <div className="flex gap-2 pt-3">
                          <button
                            onClick={async () => {
                              setAuthBusy(true);
                              try {
                                const acc = await invoke<AuthAccount>("ms_refresh_session");
                                setAccount(acc);
                                setStatus("Session refreshed");
                                toast.success("Session refreshed");
                              } catch (err) {
                                setAuthError(String(err));
                                toast.error(String(err));
                              } finally {
                                setAuthBusy(false);
                              }
                            }}
                            className="rounded-lg border border-white/[0.08] bg-[#1f241f] px-3 py-1.5 text-[12px] hover:bg-[#252b25]"
                          >
                            {authBusy ? "Refreshing" : "Refresh session"}
                          </button>
                          <button
                            onClick={handleSignOut}
                            className="flex items-center gap-1.5 rounded-lg border border-white/[0.08] px-3 py-1.5 text-[12px] text-[#a8b0a4] hover:border-[#e5534b]/50 hover:bg-[#e5534b]/10 hover:text-[#e5534b]"
                          >
                            <LogOut className="h-3.5 w-3.5" />
                            Sign out
                          </button>
                        </div>
                      </div>
                    ) : (
                      <div className="space-y-3">
                        <p className="text-[13px] text-[#a8b0a4]">
                          Sign in with Microsoft using Device Code OAuth (requires an Azure Entra ID
                          App Registration Client ID).
                        </p>
                        <input
                          value={settings.azure_client_id}
                          onChange={(e) =>
                            setSettings((s) => ({ ...s, azure_client_id: e.target.value }))
                          }
                          placeholder="Azure application (client) ID"
                          className="h-9 w-full rounded-lg border border-white/[0.08] bg-[#171b17] px-3 text-[13px] placeholder-[#6f776b] focus:border-[#46c959]/60 focus:outline-none"
                        />
                        <motion.button
                          whileTap={{ scale: 0.97 }}
                          onClick={handleMsSignIn}
                          disabled={authBusy}
                          className="mc-play-btn rounded-lg bg-[#46c959] px-4 py-2 text-[13px] font-semibold text-[#0b170d] transition-colors hover:bg-[#56d969] disabled:opacity-50"
                        >
                          {authBusy ? "Waiting for browser" : "Sign in with Microsoft"}
                        </motion.button>

                        {authPrompt && (
                          <div className="space-y-2 rounded-xl border border-[#f0b429]/30 bg-[#171b17] p-4">
                            <div className="text-[12px] text-[#a8b0a4]">
                              Enter this code in your browser
                            </div>
                            <div className="select-text font-mono text-[26px] font-semibold tracking-wider text-[#f0b429]">
                              {authPrompt.user_code}
                            </div>
                            <button
                              onClick={() => {
                                navigator.clipboard.writeText(authPrompt.user_code);
                                toast.success("Code copied to clipboard");
                                invoke("open_external_url", { url: authPrompt.verification_uri });
                              }}
                              className="flex items-center gap-1.5 rounded-lg border border-white/[0.08] bg-[#1f241f] px-3 py-1.5 text-[12px] hover:bg-[#2b322b]"
                            >
                              <ExternalLink className="h-3.5 w-3.5" />
                              Copy code and open browser
                            </button>
                          </div>
                        )}
                        {authError && <p className="text-[12px] text-[#e5534b]">{authError}</p>}
                      </div>
                    )}

                    <div className="border-t border-white/[0.08] pt-4 text-[12px] text-[#6f776b]">
                      Offline player name:{" "}
                      <span className="text-[#f0f2ee]">{settings.username}</span> (change in Settings)
                    </div>
                  </div>

                  {/* Interactive 3D Skin Viewer (lazy-loaded to keep startup fast) */}
                  <div className="flex flex-col items-center justify-center rounded-2xl border border-white/[0.08] bg-[#131613] p-4">
                    <Suspense
                      fallback={
                        <div className="flex h-[270px] w-[220px] items-center justify-center text-[12px] text-[#6f776b]">
                          Loading 3D preview...
                        </div>
                      }
                    >
                      <SkinViewer
                        uuid={account?.uuid ?? null}
                        username={account?.username ?? settings.username}
                        customSkinUrl={!account ? offlineSkin : null}
                        width={220}
                        height={270}
                      />
                    </Suspense>
                    <span className="mt-1 text-[11px] text-[#6f776b]">
                      Drag to rotate · {account ? account.username : settings.username}
                    </span>
                    {!account && (
                      <div className="mt-3 flex w-full gap-1.5">
                        <input
                          ref={skinInputRef}
                          type="file"
                          accept="image/png"
                          className="hidden"
                          onChange={(e) => {
                            const file = e.target.files?.[0];
                            if (!file) return;
                            const reader = new FileReader();
                            reader.onload = async () => {
                              const dataUrl = String(reader.result);
                              try {
                                const saved = await invoke<string>("save_offline_skin", {
                                  base64Png: dataUrl,
                                });
                                setOfflineSkin(saved);
                                toast.success("Offline skin updated");
                              } catch (err) {
                                toast.error(String(err));
                              }
                            };
                            reader.readAsDataURL(file);
                            e.target.value = "";
                          }}
                        />
                        <button
                          type="button"
                          onClick={() => skinInputRef.current?.click()}
                          className="flex-1 rounded-lg border border-white/[0.1] bg-[#1f241f] py-1.5 text-[11px] font-medium text-[#f0f2ee] transition-colors hover:border-[#46c959]/50 hover:text-[#46c959]"
                        >
                          Upload .png skin
                        </button>
                        {offlineSkin && (
                          <button
                            type="button"
                            onClick={async () => {
                              await invoke("clear_offline_skin");
                              setOfflineSkin(null);
                              toast.success("Reset to default Steve skin");
                            }}
                            className="rounded-lg border border-white/[0.1] px-2.5 py-1.5 text-[11px] text-[#a8b0a4] hover:border-[#e5534b]/50 hover:text-[#e5534b]"
                          >
                            Reset
                          </button>
                        )}
                      </div>
                    )}
                  </div>
                </div>
              )}

              {tab === "console" && (
                <>
                  <div className="mb-3 flex items-center justify-between">
                    <h1 className="text-[16px] font-semibold text-[#f0f2ee]">Console</h1>
                    <div className="flex items-center gap-2">
                      <button
                        onClick={handleCopyLogs}
                        className="flex items-center gap-1.5 rounded-lg border border-white/[0.08] bg-[#1f241f] px-3 py-1.5 text-[12px] hover:bg-[#252b25]"
                      >
                        <Copy className="h-3.5 w-3.5" />
                        Copy log
                      </button>
                      <button
                        onClick={() => setLogs([])}
                        className="rounded-lg border border-white/[0.08] bg-[#1f241f] px-3 py-1.5 text-[12px] hover:bg-[#252b25]"
                      >
                        Clear
                      </button>
                    </div>
                  </div>
                  <div className="flex-1 select-text overflow-y-auto rounded-xl border border-white/[0.08] bg-[#131613] p-3.5 font-mono text-[12px] leading-relaxed">
                    {logs.map((line, idx) => (
                      <div
                        key={idx}
                        className={
                          line.includes("[ERROR]") || line.includes("[STDERR]")
                            ? "text-[#e5534b]"
                            : line.includes("[Minecrust]") || line.includes("[Auth]")
                              ? "text-[#46c959]"
                              : "text-[#a8b0a4]"
                        }
                      >
                        {line}
                      </div>
                    ))}
                    <div ref={logEndRef} />
                  </div>
                </>
              )}

              {tab === "settings" && (
                <div className="max-w-md space-y-5">
                  <h1 className="border-b border-white/[0.08] pb-3 text-[16px] font-semibold">
                    Settings
                  </h1>
                  <div className="space-y-1.5">
                    <label className="text-[12px] text-[#a8b0a4]">Offline player name</label>
                    <input
                      value={settings.username}
                      onChange={(e) => setSettings((s) => ({ ...s, username: e.target.value }))}
                      className="h-9 w-full rounded-lg border border-white/[0.08] bg-[#171b17] px-3 text-[13px] focus:border-[#46c959]/60 focus:outline-none"
                    />
                  </div>
                  <div className="space-y-2">
                    <div className="flex justify-between text-[12px]">
                      <span className="text-[#a8b0a4]">Default memory</span>
                      <span className="tabular text-[#f0f2ee]">{settings.default_ram_mb} MB</span>
                    </div>
                    <input
                      type="range"
                      min={1024}
                      max={12288}
                      step={512}
                      value={settings.default_ram_mb}
                      onChange={(e) =>
                        setSettings((s) => ({ ...s, default_ram_mb: Number(e.target.value) }))
                      }
                      className="mc-slider"
                    />
                  </div>
                  <div className="flex items-center justify-between rounded-xl border border-white/[0.08] bg-[#171b17] px-4 py-3">
                    <div>
                      <div className="text-[13px] font-medium text-[#f0f2ee]">
                        Hide launcher while playing
                      </div>
                      <div className="text-[11px] text-[#6f776b]">
                        Hides Minecrust when Minecraft opens and restores it on exit
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() =>
                        setSettings((s) => ({ ...s, close_on_launch: !s.close_on_launch }))
                      }
                      className={`relative h-6 w-11 rounded-full transition-colors ${
                        settings.close_on_launch ? "bg-[#46c959]" : "bg-[#252b25]"
                      }`}
                    >
                      <span
                        className={`absolute top-0.5 h-5 w-5 rounded-full bg-[#f0f2ee] transition-transform ${
                          settings.close_on_launch ? "translate-x-5" : "translate-x-0.5"
                        }`}
                      />
                    </button>
                  </div>
                  <div className="select-text text-[12px] text-[#6f776b]">
                    Data directory: <span className="font-mono text-[#a8b0a4]">{dataDir}</span>
                  </div>
                  <div className="flex items-center gap-2.5">
                    <motion.button
                      whileTap={{ scale: 0.96 }}
                      onClick={handleSaveSettings}
                      className="rounded-lg bg-[#f0f2ee] px-4 py-2 text-[12px] font-semibold text-[#0f110f] transition-colors hover:bg-white"
                    >
                      Save settings
                    </motion.button>
                    <motion.button
                      whileTap={{ scale: 0.96 }}
                      onClick={handleCopyLogs}
                      className="flex items-center gap-1.5 rounded-lg border border-white/[0.08] bg-[#1f241f] px-4 py-2 text-[12px] font-medium text-[#f0f2ee] transition-colors hover:bg-[#2b322b]"
                    >
                      <Copy className="h-3.5 w-3.5" />
                      Copy log
                    </motion.button>
                  </div>
                </div>
              )}
            </motion.div>
          </AnimatePresence>
        </div>

        {/* Right Inspector (hidden on Mods tab for full breathing room) */}
        {tab !== "mods" && (
        <aside className="flex w-[310px] shrink-0 flex-col border-l border-white/[0.08] bg-[#131613] p-5">
          {selected ? (
            <>
              <div className="flex items-center gap-3">
                <BlockIcon loader={selected.loader} size={36} />
                <div className="min-w-0">
                  <h2 className="truncate text-[16px] font-semibold leading-tight text-[#f0f2ee]">
                    {selected.name}
                  </h2>
                  <p className="text-[12px]" style={{ color: selectedTheme.accent }}>
                    {selected.loader} {selected.version_id}
                  </p>
                </div>
              </div>

              {download && (
                <div className="mt-4 space-y-1.5 rounded-lg border border-white/[0.08] bg-[#171b17] p-3">
                  <div className="flex justify-between text-[11px] text-[#a8b0a4]">
                    <span className="truncate">{download.stage}</span>
                    <span className="tabular text-[#38c5e8]">
                      {download.done}/{download.total}
                    </span>
                  </div>
                  <div className="h-1.5 w-full overflow-hidden rounded-full bg-[#252b25]">
                    <div
                      className="h-full bg-[#46c959] transition-[width] duration-150"
                      style={{
                        width: `${download.total > 0 ? Math.min(100, (download.done / download.total) * 100) : 0}%`,
                      }}
                    />
                  </div>
                </div>
              )}

              <div className="my-5 border-t border-white/[0.08]" />

              <div className="space-y-2.5">
                <div className="flex justify-between text-[12px]">
                  <span className="text-[#a8b0a4]">Memory</span>
                  <AnimatedNumber
                    value={selected.ram_mb}
                    suffix=" MB"
                    className="font-medium text-[#f0f2ee]"
                  />
                </div>
                <input
                  type="range"
                  min={1024}
                  max={12288}
                  step={512}
                  value={selected.ram_mb}
                  onChange={(e) => handleUpdateSelected({ ram_mb: Number(e.target.value) })}
                  className="mc-slider"
                />
              </div>

              <div className="my-5 border-t border-white/[0.08]" />

              <div className="space-y-2">
                <div className="flex items-center justify-between text-[12px]">
                  <label className="text-[#a8b0a4]">Java runtime</label>
                  <span className="tabular text-[11px] text-[#6f776b]">
                    Needs JDK {requiredJavaMajor(selected.version_id)}
                  </span>
                </div>
                <select
                  value={selected.java_path ?? javaRuntimes[0]?.path ?? ""}
                  onChange={(e) => handleUpdateSelected({ java_path: e.target.value })}
                  className="h-9 w-full rounded-lg border border-white/[0.08] bg-[#171b17] px-2.5 text-[12px] text-[#f0f2ee] focus:border-[#46c959]/60 focus:outline-none"
                >
                  {javaRuntimes.map((j) => (
                    <option key={j.path} value={j.path}>
                      JDK {j.major} — {j.vendor} ({j.version})
                    </option>
                  ))}
                </select>
                {(() => {
                  const req = requiredJavaMajor(selected.version_id);
                  const hasReq = javaRuntimes.some((j) => j.major === req || (req >= 17 && j.major > req));
                  if (hasReq) return null;
                  return (
                    <button
                      type="button"
                      onClick={() => handleInstallJava(req)}
                      disabled={download != null}
                      className="flex w-full items-center justify-center gap-1.5 rounded-lg border border-[#f0b429]/40 bg-[#f0b429]/10 py-1.5 text-[11px] font-medium text-[#f0b429] transition-colors hover:bg-[#f0b429]/20 disabled:opacity-40"
                    >
                      <Download className="h-3 w-3" />
                      Install Temurin JDK {req}
                    </button>
                  );
                })()}
              </div>

              <div className="my-5 border-t border-white/[0.08]" />

              <dl className="space-y-2.5 text-[12px]">
                <Row
                  k="Account"
                  v={account ? account.username : `${settings.username} (Offline)`}
                />
                <Row k="Last played" v={selected.last_played ?? "Never"} />
                <Row k="Loader" v={selected.loader} />
                <Row k="Version" v={selected.version_id} />
              </dl>

              <div className="mt-auto flex gap-2 border-t border-white/[0.08] pt-4">
                <motion.button
                  whileTap={{ scale: 0.96 }}
                  onClick={() => invoke("open_instance_folder", { id: selected.id })}
                  className="flex flex-1 items-center justify-center gap-1.5 rounded-lg border border-white/[0.08] bg-[#1f241f] py-2 text-[12px] text-[#f0f2ee] transition-colors hover:bg-[#2b322b]"
                >
                  <FolderOpen className="h-3.5 w-3.5" />
                  Open folder
                </motion.button>
                <motion.button
                  whileTap={{ scale: 0.94 }}
                  onClick={() => handleDelete(selected.id)}
                  disabled={instances.length <= 1}
                  aria-label="Delete instance"
                  className="flex items-center justify-center rounded-lg border border-white/[0.08] px-3 py-2 text-[#a8b0a4] transition-colors hover:border-[#e5534b]/50 hover:bg-[#e5534b]/10 hover:text-[#e5534b] disabled:opacity-30"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </motion.button>
              </div>
            </>
          ) : (
            <p className="text-[13px] text-[#6f776b]">Select an instance.</p>
          )}
        </aside>
        )}
      </main>

      {/* Floating Launch / Download Progress Dock */}
      <AnimatePresence>
        {download && (
          <motion.div
            initial={{ opacity: 0, y: 24 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: 20 }}
            transition={{ type: "spring", stiffness: 420, damping: 32 }}
            className="fixed bottom-10 left-1/2 z-40 w-[440px] -translate-x-1/2 rounded-xl border border-white/[0.12] bg-[#171b17]/95 px-4 py-3 shadow-2xl backdrop-blur-md"
          >
            <div className="flex items-center justify-between text-[12px]">
              <span className="truncate font-medium text-[#f0f2ee]">{download.stage}</span>
              <AnimatedNumber
                value={
                  download.total > 0
                    ? Math.min(100, Math.round((download.done / download.total) * 100))
                    : 0
                }
                suffix="%"
                className="font-medium text-[#38c5e8]"
              />
            </div>
            <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[#252b25]">
              <div
                className="h-full bg-[#46c959] transition-[width] duration-150"
                style={{
                  width: `${
                    download.total > 0 ? Math.min(100, (download.done / download.total) * 100) : 0
                  }%`,
                }}
              />
            </div>
            <div className="mt-1 truncate font-mono text-[10px] text-[#6f776b]">
              {download.current_file}
            </div>
          </motion.div>
        )}
      </AnimatePresence>

      {/* Bottom status bar */}
      <footer className="flex h-7 shrink-0 items-center justify-between border-t border-white/[0.08] bg-[#131613] px-5 text-[12px]">
        <div className="flex items-center gap-3">
          <span className={runningPid != null ? "text-[#46c959]" : "text-[#a8b0a4]"}>{status}</span>
          {updateInfo && (
            <button
              onClick={() => invoke("open_external_url", { url: updateInfo.url })}
              className="rounded bg-[#46c959]/15 px-2 py-0.5 text-[11px] font-medium text-[#46c959] transition-colors hover:bg-[#46c959]/25"
            >
              Update v{updateInfo.latest} available
            </button>
          )}
        </div>
        <button
          onClick={() => setTab("account")}
          className="rounded px-2 py-0.5 text-[#a8b0a4] transition-colors hover:bg-[#1f241f] hover:text-[#f0f2ee]"
        >
          {account ? (
            <span className="text-[#46c959]">Online: {account.username}</span>
          ) : (
            `Offline: ${settings.username}`
          )}
        </button>
      </footer>

      {/* Drag-and-drop .mrpack overlay */}
      <AnimatePresence>
        {draggingPack && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center border-2 border-dashed border-[#46c959] bg-[#0f110f]/80 backdrop-blur-sm"
          >
            <div className="rounded-2xl border border-[#46c959]/40 bg-[#171b17] px-8 py-6 text-center">
              <div className="text-[16px] font-semibold text-[#f0f2ee]">
                Drop .mrpack to import modpack
              </div>
              <div className="mt-1 text-[12px] text-[#a8b0a4]">
                Creates a new isolated instance automatically
              </div>
            </div>
          </motion.div>
        )}
      </AnimatePresence>

      {/* Right-click context menu for instance cards */}
      <AnimatePresence>
        {ctxMenu && (
          <motion.div
            initial={{ opacity: 0, scale: 0.95 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0, scale: 0.95 }}
            transition={{ duration: 0.1 }}
            style={{
              left: Math.min(ctxMenu.x, window.innerWidth - 196),
              top: Math.min(ctxMenu.y, window.innerHeight - 176),
            }}
            onClick={(e) => e.stopPropagation()}
            className="fixed z-50 w-44 rounded-xl border border-white/[0.12] bg-[#171b17] p-1.5 shadow-2xl"
          >
            <div className="truncate px-2.5 py-1 text-[11px] text-[#6f776b]">
              {ctxMenu.instance.name}
            </div>
            <button
              onClick={() => {
                const inst = ctxMenu.instance;
                setCtxMenu(null);
                handleLaunch(inst);
              }}
              className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[12px] text-[#46c959] hover:bg-[#252b25]"
            >
              <Play className="h-3.5 w-3.5 fill-current" />
              Play
            </button>
            <button
              onClick={() => {
                const id = ctxMenu.instance.id;
                setCtxMenu(null);
                handleDuplicate(id);
              }}
              className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[12px] text-[#f0f2ee] hover:bg-[#252b25]"
            >
              <Copy className="h-3.5 w-3.5 text-[#a8b0a4]" />
              Duplicate
            </button>
            <button
              onClick={() => {
                const id = ctxMenu.instance.id;
                setCtxMenu(null);
                invoke("open_instance_folder", { id });
              }}
              className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[12px] text-[#f0f2ee] hover:bg-[#252b25]"
            >
              <FolderOpen className="h-3.5 w-3.5 text-[#a8b0a4]" />
              Open folder
            </button>
            <div className="my-1 border-t border-white/[0.08]" />
            <button
              disabled={instances.length <= 1}
              onClick={() => {
                const id = ctxMenu.instance.id;
                setCtxMenu(null);
                handleDelete(id);
              }}
              className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[12px] text-[#e5534b] hover:bg-[#e5534b]/10 disabled:opacity-40"
            >
              <Trash2 className="h-3.5 w-3.5" />
              Delete
            </button>
          </motion.div>
        )}
      </AnimatePresence>

      {/* New instance modal */}
      <AnimatePresence>
        {showNew && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.14 }}
            className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 backdrop-blur-[3px]"
            onClick={() => setShowNew(false)}
          >
            <motion.form
              initial={{ opacity: 0, scale: 0.94, y: 12 }}
              animate={{ opacity: 1, scale: 1, y: 0 }}
              exit={{ opacity: 0, scale: 0.95, y: 8 }}
              transition={{ type: "spring", stiffness: 420, damping: 32 }}
              onClick={(e) => e.stopPropagation()}
              onSubmit={handleCreateInstance}
              className="w-[440px] space-y-4 rounded-2xl border border-white/[0.12] bg-[#171b17] p-6"
            >
              <div className="flex items-center justify-between border-b border-white/[0.08] pb-3">
                <div className="flex items-center gap-2.5">
                  <BlockIcon loader={newLoader} size={26} />
                  <h2 className="text-[16px] font-semibold">New instance</h2>
                </div>
                <button
                  type="button"
                  onClick={() => setShowNew(false)}
                  className="rounded-lg p-1 text-[#a8b0a4] hover:bg-[#252b25] hover:text-[#f0f2ee]"
                >
                  <X className="h-4 w-4" />
                </button>
              </div>
              <div className="space-y-1.5">
                <label className="text-[12px] text-[#a8b0a4]">Name</label>
                <input
                  value={newName}
                  onChange={(e) => setNewName(e.target.value)}
                  placeholder="Survival world"
                  className="h-9 w-full rounded-lg border border-white/[0.08] bg-[#0f110f] px-3 text-[13px] focus:border-[#46c959]/60 focus:outline-none"
                />
              </div>
              <div className="space-y-1.5">
                <label className="text-[12px] text-[#a8b0a4]">Version</label>
                <select
                  value={newVersion}
                  onChange={(e) => setNewVersion(e.target.value)}
                  className="h-9 w-full rounded-lg border border-white/[0.08] bg-[#0f110f] px-2.5 text-[13px] focus:outline-none"
                >
                  {(versions.length
                    ? versions
                        .filter((v) => v.type === "release")
                        .slice(0, 40)
                        .map((v) => v.id)
                    : ["1.21.4", "1.21.1", "1.20.4", "1.19.4"]
                  ).map((id) => (
                    <option key={id} value={id}>
                      {id}
                      {latestRelease && id === latestRelease.id ? " (Latest)" : ""}
                    </option>
                  ))}
                </select>
              </div>
              <div className="space-y-1.5">
                <label className="text-[12px] text-[#a8b0a4]">Loader</label>
                <div className="grid grid-cols-4 gap-1 rounded-xl border border-white/[0.08] bg-[#0f110f] p-1">
                  {LOADERS.map((l) => {
                    const active = newLoader === l;
                    const lt = LOADER_THEME[l];
                    return (
                      <button
                        key={l}
                        type="button"
                        onClick={() => setNewLoader(l)}
                        className="relative rounded-lg py-1.5 text-[12px] font-medium transition-colors"
                        style={{ color: active ? lt.accent : "#a8b0a4" }}
                      >
                        {active && (
                          <motion.span
                            layoutId="loader-pill"
                            transition={{ type: "spring", stiffness: 520, damping: 36 }}
                            style={{ backgroundColor: lt.badgeBg, borderColor: lt.borderHover }}
                            className="absolute inset-0 rounded-lg border"
                          />
                        )}
                        <span className="relative z-10">{l}</span>
                      </button>
                    );
                  })}
                </div>
              </div>
              <div className="space-y-2">
                <div className="flex justify-between text-[12px]">
                  <span className="text-[#a8b0a4]">Memory</span>
                  <span className="tabular">{newRam} MB</span>
                </div>
                <input
                  type="range"
                  min={1024}
                  max={12288}
                  step={512}
                  value={newRam}
                  onChange={(e) => setNewRam(Number(e.target.value))}
                  className="mc-slider"
                />
              </div>
              <div className="flex justify-end gap-2 pt-2">
                <button
                  type="button"
                  onClick={() => setShowNew(false)}
                  className="rounded-lg border border-white/[0.08] px-3.5 py-1.5 text-[12px] text-[#a8b0a4] hover:bg-[#252b25]"
                >
                  Cancel
                </button>
                <motion.button
                  whileTap={{ scale: 0.96 }}
                  type="submit"
                  className="mc-play-btn rounded-lg bg-[#46c959] px-4 py-1.5 text-[12px] font-semibold text-[#0b170d] hover:bg-[#56d969]"
                >
                  Create instance
                </motion.button>
              </div>
            </motion.form>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

/** Flat Minecraft block avatar colored by loader */
function BlockIcon({ loader, size = 32 }: { loader: Loader; size?: number }) {
  const t = LOADER_THEME[loader];
  const topH = Math.round(size * 0.36);
  const notch = Math.round(size * 0.14);

  return (
    <div
      style={{ width: size, height: size, background: t.body }}
      className="mc-cube shrink-0"
    >
      <div style={{ height: topH, background: t.top }} className="w-full" />
      <div className="flex w-full" style={{ height: notch }}>
        <div className="w-1/4" style={{ background: t.accent }} />
        <div className="w-1/4" style={{ background: "transparent" }} />
        <div className="w-1/4" style={{ background: t.accent }} />
        <div className="w-1/4" style={{ background: "transparent" }} />
      </div>
    </div>
  );
}

function Row({ k, v }: { k: string; v: string }) {
  return (
    <div className="flex items-center justify-between gap-2">
      <dt className="text-[#6f776b]">{k}</dt>
      <dd className="tabular truncate text-[#f0f2ee]">{v}</dd>
    </div>
  );
}
