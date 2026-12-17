export interface AppInfo {
  name: string;
  version: string;
  identifier: string;
  platform: string;
  arch: string;
  profile: string;
}

export interface PathsReport {
  root: string;
  database: string;
  instances: string;
  java: string;
  downloads: string;
  logs: string;
}

export interface DatabaseHealth {
  schemaVersion: number;
  instanceCount: number;
  settingCount: number;
}

export interface HealthReport {
  app: AppInfo;
  database: DatabaseHealth;
  paths: PathsReport;
  writable: boolean;
}

export interface VersionInfo {
  id: string;
  kind: string;
}

export interface VersionList {
  latestRelease: string;
  latestSnapshot: string;
  versions: VersionInfo[];
}

export interface InstanceSummary {
  id: string;
  name: string;
  minecraftVersion: string;
  loader: string;
  loaderVersion: string | null;
  gameDirectory: string;
  javaPath: string | null;
  memoryMinMb: number;
  memoryMaxMb: number;
  installed: boolean;
  lastPlayedAt: string | null;
  iconUrl: string | null;
}

export interface AccountSummary {
  id: string;
  kind: "microsoft" | "offline" | "elyby";
  name: string;
  uuid: string;
  skinUrl: string | null;
  isDefault: boolean;
  isAdmin: boolean;
  createdAt: string;
  lastUsedAt: string | null;
}

export interface Announcement {
  id: number;
  title: string;
  body: string;
  createdAt: string;
}

export interface AnnouncementFeed {
  configured: boolean;
  announcements: Announcement[];
}

export interface AnnouncementsStatus {
  isAdmin: boolean;
  configured: boolean;
  url: string;
  hasAnonKey: boolean;
  hasAdminKey: boolean;
}

export interface MicrosoftCode {
  flowId: string;
  userCode: string;
  verificationUri: string;
  verificationUriComplete: string;
  message: string;
  expiresIn: number;
  clientId: string;
}

export interface MicrosoftResult {
  flowId: string;
  status: "done" | "error" | "cancelled";
  account: AccountSummary | null;
  message: string;
}

export interface LaunchResult {
  pid: number;
  instance: string;
  account: string;
  kind: string;
  agent: string | null;
}

export interface InstanceInput {
  name: string;
  minecraftVersion: string;
  loader: string;
  loaderVersion: string | null;
  memoryMinMb: number;
  memoryMaxMb: number;
  javaPath: string | null;
  gameDirectory: string | null;
}

export interface InstanceCopyInput {
  sourceId: string;
  name: string;
  copyMemory: boolean;
  copySettings: boolean;
}

export interface LauncherSettings {
  memoryMinMb: number;
  memoryMaxMb: number;
  javaPath: string;
  downloadDir: string;
  theme: string;
  activeInstance: string | null;
  microsoftClientId: string;
  showConsoleOnExit: boolean;
  launchBehavior: string;
  curseforgeApiKey: string;
}

export interface JavaInfo {
  path: string;
  version: string;
  major: number;
  vendor: string;
  bundled: boolean;
}

export interface JavaDecision {
  path: string;
  major: number;
  required: number;
  compatible: boolean;
  source: "auto" | "profile" | "bundled" | "missing";
  message: string;
}

export interface MemoryInfo {
  totalMb: number;
  availableMb: number;
  usedPercent: number;
}

export interface InstanceFolders {
  game: string;
  mods: string;
  resourcepacks: string;
  shaderpacks: string;
  saves: string;
  screenshots: string;
  config: string;
  logs: string;
  crashReports: string;
  datapacks: string;
}

export interface FolderEntry {
  name: string;
  path: string;
  isDir: boolean;
  size: number;
  modified: string | null;
  iconUrl: string | null;
  displayName: string | null;
}

export interface GameLogLine {
  instanceId: string;
  stream: string;
  level: "info" | "warn" | "error";
  line: string;
}

export interface GameExit {
  instanceId: string;
  code: number | null;
  crashed: boolean;
  durationSecs: number;
  logPath: string;
  crashReport: string | null;
  crashSummary: string | null;
}

export interface RunningGame {
  instanceId: string;
  pid: number;
  startedAt: string;
}

export interface CrashReport {
  name: string;
  path: string;
  size: number;
  modified: string | null;
}

export interface InstallProgress {
  profileId: string;
  phase:
    | "preparing"
    | "checking"
    | "downloading"
    | "finalizing"
    | "done"
    | "error"
    | "cancelled";
  percent: number;
  downloaded: number;
  total: number;
  speed: number;
  etaSeconds: number | null;
  filesChecked: number;
  filesTotal: number;
  message: string;
}

export type ProjectType = "mod" | "modpack" | "shader" | "resourcepack";

export interface SearchHit {
  projectId: string;
  slug: string;
  title: string;
  description: string;
  iconUrl: string | null;
  downloads: number;
  follows: number;
  author: string;
  categories: string[];
  versions: string[];
  projectType: string;
}

export interface ModSearchResult {
  query: string;
  totalHits: number;
  offset: number;
  hits: SearchHit[];
}

export interface SearchQuery {
  query: string;
  projectType: ProjectType;
  categories: string[];
  gameVersion: string;
  loader: string;
  index: string;
  limit: number;
  offset: number;
}

export interface GalleryImage {
  url: string;
  featured: boolean;
  title: string | null;
  description: string | null;
}

export interface ModProject {
  id: string;
  slug: string;
  title: string;
  description: string;
  body: string;
  iconUrl: string | null;
  downloads: number;
  followers: number;
  categories: string[];
  additionalCategories: string[];
  loaders: string[];
  gameVersions: string[];
  projectType: string;
  gallery: GalleryImage[];
  sourceUrl: string | null;
  issuesUrl: string | null;
}

export interface VersionFile {
  url: string;
  filename: string;
  primary: boolean;
  size: number;
  hashes: { sha1?: string; sha512?: string } | null;
}

export interface VersionDependency {
  versionId: string | null;
  projectId: string | null;
  fileName: string | null;
  dependencyType: string;
}

export interface ModVersion {
  id: string;
  projectId: string;
  name: string;
  versionNumber: string;
  versionType: string;
  gameVersions: string[];
  loaders: string[];
  files: VersionFile[];
  dependencies: VersionDependency[];
  datePublished: string;
  downloads: number;
}

export interface ModrinthTag {
  name: string;
  projectType: string | null;
  header: string | null;
}

export interface ModrinthTags {
  categories: ModrinthTag[];
  loaders: ModrinthTag[];
  gameVersions: { version: string; versionType: string; major: boolean }[];
}

export interface InstalledContent {
  id: string;
  instanceId: string;
  projectId: string;
  versionId: string;
  projectType: string;
  name: string;
  filename: string;
  relativePath: string;
  iconUrl: string | null;
  versionNumber: string;
  enabled: boolean;
  installedAt: string;
}

export interface InstallReport {
  installed: InstalledContent[];
  warnings: string[];
  message: string;
}

export interface DependencyPreviewItem {
  projectId: string;
  title: string;
  slug: string;
  iconUrl: string | null;
  projectType: string;
  versionId: string;
  versionNumber: string;
  fileName: string;
  alreadyInstalled: boolean;
  resolved: boolean;
}

export interface CurseForgeStatus {
  hasKey: boolean;
}

export interface CurseForgeHit {
  id: string;
  name: string;
  summary: string;
  iconUrl: string | null;
  websiteUrl: string | null;
  downloads: number;
  author: string;
  projectType: string;
  dateModified: string;
}

export interface CurseForgeSearchResult {
  total: number;
  offset: number;
  hits: CurseForgeHit[];
}

export interface CurseForgeFile {
  id: string;
  name: string;
  fileName: string;
  releaseType: string;
  gameVersions: string[];
  downloadUrl: string | null;
  fileDate: string;
  size: number;
  requiredDependencies: number;
}

export interface CurseForgeQuery {
  query: string;
  projectType: ProjectType;
  gameVersion: string;
  loader: string;
  index: string;
  offset: number;
  limit: number;
}

export interface ModpackReport {
  name: string;
  installedFiles: number;
  overrides: number;
  skippedExternal: string[];
  skippedUnsupported: string[];
  warnings: string[];
  message: string;
}
