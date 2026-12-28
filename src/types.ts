export type AppTab =
  | "instances"
  | "mods"
  | "versions"
  | "java"
  | "account"
  | "console"
  | "settings";

export type Loader = "Vanilla" | "Fabric" | "NeoForge" | "Forge";

export interface Instance {
  id: string;
  name: string;
  version_id: string;
  loader: Loader;
  ram_mb: number;
  java_path: string | null;
  jvm_args: string;
  last_played: string | null;
  total_minutes: number;
  notes: string;
}

export interface Settings {
  username: string;
  default_ram_mb: number;
  show_snapshots: boolean;
  close_on_launch: boolean;
  selected_java: string | null;
  azure_client_id: string;
}

export interface JavaRuntime {
  path: string;
  version: string;
  major: number;
  vendor: string;
}

export interface VersionSummary {
  id: string;
  type: string;
  url: string;
  releaseTime: string;
}

export interface DownloadProgress {
  stage: string;
  done: number;
  total: number;
  current_file: string;
}

export interface AuthAccount {
  username: string;
  uuid: string;
  mc_access_token: string;
  ms_refresh_token: string;
  expires_at_unix: number;
}

export interface DeviceCodePrompt {
  device_code: string;
  user_code: string;
  verification_uri: string;
  expires_in: number;
  interval: number;
  message: string;
}

export interface BootstrapData {
  instances: Instance[];
  settings: Settings;
  java_runtimes: JavaRuntime[];
  cached_versions: string[];
  account: AuthAccount | null;
  data_dir: string;
}

export interface SystemMetrics {
  cpu_pct: number;
  mem_used_gb: number;
  mem_total_gb: number;
}

export interface ModProject {
  project_id: string;
  slug: string;
  title: string;
  description: string;
  author: string;
  downloads: number;
  icon_url: string | null;
  project_type: string;
}
