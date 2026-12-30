import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import { toast } from "sonner";
import { Download, Loader2, Package, Search, Trash2 } from "lucide-react";
import type { Instance, ModProject } from "../types";

type ProjectKind = "mod" | "modpack" | "shader" | "resourcepack";

const KINDS: { id: ProjectKind; label: string; folder: string }[] = [
  { id: "mod", label: "Mods", folder: "mods" },
  { id: "modpack", label: "Modpacks", folder: "mods" },
  { id: "shader", label: "Shaders", folder: "shaderpacks" },
  { id: "resourcepack", label: "Resource packs", folder: "resourcepacks" },
];

interface ModsPanelProps {
  instance: Instance | null;
  onModpackInstalled?: (created: Instance, all: Instance[]) => void;
}

export const ModsPanel: React.FC<ModsPanelProps> = ({ instance, onModpackInstalled }) => {
  const [kind, setKind] = useState<ProjectKind>("mod");
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<ModProject[]>([]);
  const [installed, setInstalled] = useState<string[]>([]);
  const [loading, setLoading] = useState(false);
  const [installingId, setInstallingId] = useState<string | null>(null);

  const folder = KINDS.find((k) => k.id === kind)?.folder ?? "mods";

  const refreshInstalled = async () => {
    if (!instance) return;
    const files = await invoke<string[]>("list_instance_mods", {
      instanceId: instance.id,
      subfolder: folder,
    });
    setInstalled(files);
  };

  const runSearch = async (q = query) => {
    if (!instance) return;
    setLoading(true);
    try {
      const hits = await invoke<ModProject[]>("modrinth_search", {
        query: q,
        gameVersion: instance.version_id,
        loader: instance.loader,
        projectType: kind,
      });
      setResults(hits);
    } catch (err) {
      toast.error(String(err));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (instance) {
      refreshInstalled();
      runSearch("");
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [instance?.id, kind]);

  const handleInstall = async (p: ModProject) => {
    if (installingId) return;
    if (kind === "modpack") {
      setInstallingId(p.project_id);
      try {
        const [created, all] = await invoke<[Instance, Instance[]]>("modrinth_install_modpack", {
          projectId: p.project_id,
          title: p.title,
        });
        toast.success(`Installed modpack "${created.name}" (${created.loader} ${created.version_id})`);
        onModpackInstalled?.(created, all);
      } catch (err) {
        toast.error(String(err));
      } finally {
        setInstallingId(null);
      }
      return;
    }
    if (!instance) return;
    setInstallingId(p.project_id);
    try {
      const file = await invoke<string>("modrinth_install", {
        instanceId: instance.id,
        projectId: p.project_id,
        gameVersion: instance.version_id,
        loader: instance.loader,
        projectType: kind,
      });
      toast.success(`Installed ${file}`);
      await refreshInstalled();
    } catch (err) {
      toast.error(String(err));
    } finally {
      setInstallingId(null);
    }
  };

  const handleRemove = async (filename: string) => {
    if (!instance) return;
    try {
      await invoke("remove_instance_mod", {
        instanceId: instance.id,
        subfolder: folder,
        filename,
      });
      toast.success(`Removed ${filename}`);
      await refreshInstalled();
    } catch (err) {
      toast.error(String(err));
    }
  };

  if (!instance) {
    return (
      <div className="flex flex-1 items-center justify-center text-[13px] text-[#6f776b]">
        Select an instance to browse Modrinth mods.
      </div>
    );
  }

  const fmtDownloads = (n: number) =>
    n >= 1_000_000
      ? `${(n / 1_000_000).toFixed(1)}M`
      : n >= 1_000
        ? `${(n / 1_000).toFixed(1)}K`
        : String(n);

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-hidden">
      {/* Header + Kind pills */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-[16px] font-semibold text-[#f0f2ee]">Modrinth Browser</h1>
          <p className="text-[12px] text-[#6f776b]">
            {kind === "modpack" ? (
              <span>Installs as a new isolated instance (all Minecraft versions)</span>
            ) : (
              <>
                Target: <span className="text-[#a8b0a4]">{instance.name}</span> · {instance.loader}{" "}
                {instance.version_id}
              </>
            )}
          </p>
        </div>

        <div className="flex items-center gap-1 rounded-xl border border-white/[0.08] bg-[#131613] p-1">
          {KINDS.map((k) => {
            const active = kind === k.id;
            return (
              <button
                key={k.id}
                onClick={() => setKind(k.id)}
                className={`relative rounded-lg px-3 py-1 text-[12px] font-medium transition-colors ${
                  active ? "text-[#f0f2ee]" : "text-[#a8b0a4] hover:text-[#f0f2ee]"
                }`}
              >
                {active && (
                  <motion.span
                    layoutId="mod-kind-pill"
                    transition={{ type: "spring", stiffness: 520, damping: 36 }}
                    className="absolute inset-0 rounded-lg bg-[#252b25]"
                  />
                )}
                <span className="relative z-10">{k.label}</span>
              </button>
            );
          })}
        </div>
      </div>

      {/* Search bar */}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          runSearch(query);
        }}
        className="flex gap-2"
      >
        <div className="relative flex-1">
          <Search className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[#6f776b]" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={`Search ${kind}s on Modrinth (e.g. Sodium, Lithium, Iris)...`}
            className="h-9 w-full rounded-lg border border-white/[0.08] bg-[#171b17] pl-9 pr-3 text-[13px] text-[#f0f2ee] placeholder-[#6f776b] focus:border-[#46c959]/60 focus:outline-none"
          />
        </div>
        <button
          type="submit"
          className="rounded-lg bg-[#46c959] px-4 text-[12px] font-semibold text-[#0b170d] transition-colors hover:bg-[#56d969]"
        >
          Search
        </button>
      </form>

      {/* Results + Installed split */}
      <div className="grid min-h-0 flex-1 grid-cols-1 gap-4 overflow-hidden lg:grid-cols-[minmax(0,1fr)_250px]">
        <div className="flex min-h-0 flex-col gap-2 overflow-y-auto pr-1">
          {loading ? (
            <div className="flex h-40 items-center justify-center gap-2 text-[13px] text-[#a8b0a4]">
              <Loader2 className="h-4 w-4 animate-spin text-[#46c959]" />
              Searching Modrinth...
            </div>
          ) : results.length === 0 ? (
            <div className="flex h-40 flex-col items-center justify-center gap-2 text-[13px] text-[#6f776b]">
              <span>
                {kind === "modpack"
                  ? "No matching modpacks found."
                  : `No matching ${kind}s found for ${instance.loader} ${instance.version_id}.`}
              </span>
              {kind === "mod" && (
                <button
                  onClick={() => setKind("modpack")}
                  className="rounded-lg border border-[#46c959]/40 bg-[#46c959]/10 px-3 py-1 text-[12px] text-[#46c959] hover:bg-[#46c959]/20"
                >
                  Search Modpacks instead
                </button>
              )}
            </div>
          ) : (
            results.map((p) => {
              const busy = installingId === p.project_id;
              return (
                <div
                  key={p.project_id}
                  className="flex items-center gap-3 rounded-xl border border-white/[0.08] bg-[#171b17] p-3 transition-colors hover:border-white/[0.14]"
                >
                  {p.icon_url ? (
                    <img
                      src={p.icon_url}
                      alt=""
                      className="h-10 w-10 shrink-0 rounded-lg bg-[#0f110f] object-cover"
                    />
                  ) : (
                    <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-[#252b25]">
                      <Package className="h-5 w-5 text-[#a8b0a4]" />
                    </div>
                  )}

                  <div className="min-w-0 flex-1">
                    <div className="flex items-baseline gap-2">
                      <span className="truncate text-[13px] font-semibold text-[#f0f2ee]">
                        {p.title}
                      </span>
                      <span className="tabular shrink-0 text-[11px] text-[#6f776b]">
                        {fmtDownloads(p.downloads)} dl
                      </span>
                    </div>
                    <p className="truncate text-[11px] text-[#a8b0a4]">{p.description}</p>
                  </div>

                  <button
                    onClick={() => handleInstall(p)}
                    disabled={busy}
                    className="flex shrink-0 items-center gap-1.5 rounded-lg border border-white/[0.1] bg-[#1f241f] px-3 py-1.5 text-[12px] font-medium text-[#f0f2ee] transition-colors hover:border-[#46c959]/50 hover:text-[#46c959] disabled:opacity-50"
                  >
                    {busy ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Download className="h-3.5 w-3.5" />
                    )}
                    {busy ? "Installing" : "Install"}
                  </button>
                </div>
              );
            })
          )}
        </div>

        {/* Installed files sidebar */}
        <div className="flex min-h-0 flex-col rounded-xl border border-white/[0.08] bg-[#131613] p-3">
          <div className="mb-2 flex items-center justify-between border-b border-white/[0.06] pb-2">
            <span className="text-[12px] font-medium text-[#f0f2ee]">
              Installed ({installed.length})
            </span>
            <span className="font-mono text-[10px] text-[#6f776b]">/{folder}</span>
          </div>
          <div className="flex-1 space-y-1 overflow-y-auto">
            {installed.length === 0 ? (
              <p className="py-4 text-center text-[11px] text-[#6f776b]">Empty folder</p>
            ) : (
              installed.map((file) => (
                <div
                  key={file}
                  className="flex items-center justify-between gap-2 rounded-md px-2 py-1.5 text-[11px] hover:bg-[#1f241f]"
                >
                  <span className="truncate font-mono text-[#a8b0a4]" title={file}>
                    {file}
                  </span>
                  <button
                    onClick={() => handleRemove(file)}
                    aria-label={`Remove ${file}`}
                    className="shrink-0 text-[#6f776b] hover:text-[#e5534b]"
                  >
                    <Trash2 className="h-3 w-3" />
                  </button>
                </div>
              ))
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
