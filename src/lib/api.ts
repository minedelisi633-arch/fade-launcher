import { invoke } from "@tauri-apps/api/core";
import type {
  AccountSummary,
  Announcement,
  AnnouncementFeed,
  AnnouncementsStatus,
  AppInfo,
  CrashReport,
  CurseForgeFile,
  CurseForgeQuery,
  CurseForgeSearchResult,
  CurseForgeStatus,
  DependencyPreviewItem,
  FolderEntry,
  GameExit,
  GameLogLine,
  HealthReport,
  InstanceCopyInput,
  InstallProgress,
  InstallReport,
  InstanceInput,
  InstanceSummary,
  InstalledContent,
  InstanceFolders,
  JavaDecision,
  JavaInfo,
  LauncherSettings,
  LaunchResult,
  MemoryInfo,
  RunningGame,
  MicrosoftCode,
  ModpackReport,
  ModProject,
  ModrinthTags,
  ModSearchResult,
  ModVersion,
  SearchQuery,
  VersionList,
} from "../types";

/**
 * Backend ile tek temas noktasi.
 * Komut adlari ve parametreler Rust tarafindaki `#[tauri::command]` tanimlariyla eslesir.
 */
export const api = {
  ping: () => invoke<string>("ping"),
  appInfo: () => invoke<AppInfo>("app_info"),
  healthReport: () => invoke<HealthReport>("health_report"),
  openUrl: (url: string) => invoke<void>("open_url", { url }),

  minecraftVersions: () => invoke<VersionList>("minecraft_versions"),

  listInstances: () => invoke<InstanceSummary[]>("instances_list"),
  createInstance: (input: InstanceInput) =>
    invoke<InstanceSummary>("instances_create", { input }),
  updateInstance: (id: string, input: InstanceInput) =>
    invoke<InstanceSummary>("instances_update", { id, input }),
  copyInstance: (input: InstanceCopyInput) => invoke<InstanceSummary>("instances_copy", { input }),
  deleteInstance: (id: string) => invoke<void>("instances_delete", { id }),

  installInstance: (id: string) => invoke<void>("instances_install", { id }),
  cancelInstall: (id: string) => invoke<boolean>("instances_install_cancel", { id }),
  launchInstance: (id: string) => invoke<LaunchResult>("instances_launch", { id }),

  listAccounts: () => invoke<AccountSummary[]>("accounts_list"),
  addOfflineAccount: (name: string) =>
    invoke<AccountSummary>("accounts_offline_add", { name }),
  elybyLogin: (username: string, password: string) =>
    invoke<AccountSummary>("accounts_elyby_login", { username, password }),
  microsoftBegin: (clientId: string | null) =>
    invoke<MicrosoftCode>("accounts_microsoft_begin", { clientId }),
  microsoftCancel: (flowId: string) =>
    invoke<boolean>("accounts_microsoft_cancel", { flowId }),
  authOpenWindow: (url: string) => invoke<void>("auth_open_window", { url }),
  authCloseWindow: () => invoke<void>("auth_close_window"),
  refreshAccount: (id: string) =>
    invoke<AccountSummary>("accounts_refresh", { id }),
  setDefaultAccount: (id: string) =>
    invoke<void>("accounts_set_default", { id }),
  deleteAccount: (id: string) => invoke<void>("accounts_delete", { id }),

  javaList: () => invoke<JavaInfo[]>("java_list"),
  javaRequired: (minecraftVersion: string) =>
    invoke<number>("java_required", { minecraftVersion }),
  javaResolve: (instanceId: string) =>
    invoke<JavaDecision>("java_resolve", { instanceId }),
  javaPrepareRuntime: (instanceId: string) =>
    invoke<JavaInfo[]>("java_prepare_runtime", { instanceId }),

  systemMemory: () => invoke<MemoryInfo>("system_memory"),
  instanceFolders: (instanceId: string) =>
    invoke<InstanceFolders>("instance_folders", { instanceId }),
  folderEntries: (instanceId: string, kind: string) =>
    invoke<FolderEntry[]>("folder_entries", { instanceId, kind }),
  folderDelete: (instanceId: string, kind: string, name: string) =>
    invoke<void>("folder_delete", { instanceId, kind, name }),
  openFolder: (path: string) => invoke<void>("open_folder", { path }),

  gameState: (instanceId: string) =>
    invoke<RunningGame | null>("game_state", { instanceId }),
  gameExit: (instanceId: string) =>
    invoke<GameExit | null>("game_exit", { instanceId }),
  gameLog: (instanceId: string) =>
    invoke<GameLogLine[]>("game_log", { instanceId }),
  gameStop: (instanceId: string) =>
    invoke<boolean>("game_stop", { instanceId }),
  gameLogSave: (instanceId: string) =>
    invoke<string>("game_log_save", { instanceId }),
  crashReports: (instanceId: string) =>
    invoke<CrashReport[]>("crash_reports", { instanceId }),
  crashRead: (instanceId: string, name: string) =>
    invoke<string>("crash_read", { instanceId, name }),

  settingsGet: () => invoke<LauncherSettings>("settings_get"),
  settingsSave: (settings: LauncherSettings) =>
    invoke<LauncherSettings>("settings_save", { settings }),
  settingsSet: (key: string, value: string) =>
    invoke<void>("settings_set", { key, value }),

  modrinthSearch: (query: SearchQuery) =>
    invoke<ModSearchResult>("modrinth_search", { query }),
  modrinthProject: (id: string) =>
    invoke<ModProject>("modrinth_project", { id }),
  modrinthVersions: (id: string, gameVersion?: string, loader?: string) =>
    invoke<ModVersion[]>("modrinth_versions", {
      id,
      gameVersion: gameVersion ?? null,
      loader: loader ?? null,
    }),
  modrinthTags: () => invoke<ModrinthTags>("modrinth_tags"),

  modsList: (instanceId: string) =>
    invoke<InstalledContent[]>("mods_list", { instanceId }),
  modsInstall: (instanceId: string, projectId: string, versionId?: string | null) =>
    invoke<InstallReport>("mods_install", {
      instanceId,
      projectId,
      versionId: versionId ?? null,
    }),
  modsDependencyPreview: (instanceId: string, projectId: string, versionId?: string | null) =>
    invoke<DependencyPreviewItem[]>("mods_dependency_preview", {
      instanceId,
      projectId,
      versionId: versionId ?? null,
    }),
  modsUpdate: (id: string) => invoke<InstallReport>("mods_update", { id }),
  modsToggle: (id: string, enabled: boolean) =>
    invoke<InstalledContent>("mods_toggle", { id, enabled }),
  modsDelete: (id: string, removeFile = true) =>
    invoke<void>("mods_delete", { id, removeFile }),
  modsVerify: (instanceId: string) =>
    invoke<string[]>("mods_verify", { instanceId }),
  modpackInstall: (instanceId: string, versionId: string) =>
    invoke<ModpackReport>("modpack_install", { instanceId, versionId }),

  curseforgeStatus: () => invoke<CurseForgeStatus>("curseforge_status"),
  curseforgeSetKey: (key: string) => invoke<void>("curseforge_set_key", { key }),
  curseforgeSearch: (query: CurseForgeQuery) =>
    invoke<CurseForgeSearchResult>("curseforge_search", { query }),
  curseforgeFiles: (
    modId: string,
    gameVersion?: string | null,
    loader?: string | null,
  ) =>
    invoke<CurseForgeFile[]>("curseforge_files", {
      modId,
      gameVersion: gameVersion ?? null,
      loader: loader ?? null,
    }),
  curseforgeInstall: (instanceId: string, modId: string, fileId: string) =>
    invoke<InstallReport>("curseforge_install", { instanceId, modId, fileId }),

  announcementsList: () => invoke<AnnouncementFeed>("announcements_list"),
  announcementsStatus: () => invoke<AnnouncementsStatus>("announcements_status"),
  createAnnouncement: (title: string, body: string) =>
    invoke<Announcement>("admin_announcement_create", { title, body }),
  deleteAnnouncement: (id: number) =>
    invoke<void>("admin_announcement_delete", { id }),
  configureAnnouncements: (url: string, anonKey: string, adminKey: string | null) =>
    invoke<void>("announcements_configure", { url, anonKey, adminKey }),
};

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export type { InstallProgress };
