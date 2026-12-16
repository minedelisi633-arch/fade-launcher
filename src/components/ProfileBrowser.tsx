import { useEffect, useState, type ComponentType } from "react";
import { Button } from "./ui/Button";
import { EmptyState } from "./ui/EmptyState";
import { Modal } from "./ui/Modal";
import {
  IconCamera,
  IconDownload,
  IconFolder,
  IconImage,
  IconInbox,
  IconPuzzle,
  IconSearch,
  IconSparkles,
  IconTrash,
  IconWorld,
} from "./icons";
import { api } from "../lib/api";
import { formatBytes, formatCount, initials } from "../lib/format";
import type {
  DependencyPreviewItem,
  FolderEntry,
  InstanceFolders,
  InstanceSummary,
  ModProject,
  ModVersion,
  ProjectType,
  SearchHit,
} from "../types";

// Bu klasorlere dogrudan indirme yapilabilir; digerleri yalnizca listelenir.
const KIND_TO_TYPE: Record<string, ProjectType> = {
  mods: "mod",
  resourcepacks: "resourcepack",
  shaderpacks: "shader",
};

const KIND_NOUN: Record<string, string> = {
  mods: "mod",
  resourcepacks: "resource pack",
  shaderpacks: "shader",
};

interface FolderTab {
  kind: string;
  field: keyof InstanceFolders;
  label: string;
  hint: string;
  Icon: ComponentType<{ className?: string }>;
}

const FOLDERS: FolderTab[] = [
  { kind: "mods", field: "mods", label: "Modlar", hint: "Mod dosyaları", Icon: IconPuzzle },
  {
    kind: "resourcepacks",
    field: "resourcepacks",
    label: "Resource Packs",
    hint: "Doku paketleri",
    Icon: IconImage,
  },
  {
    kind: "shaderpacks",
    field: "shaderpacks",
    label: "Shaders",
    hint: "Shader paketleri",
    Icon: IconSparkles,
  },
  { kind: "saves", field: "saves", label: "Dünyalar", hint: "Kayıtlı dünyalar", Icon: IconWorld },
  {
    kind: "screenshots",
    field: "screenshots",
    label: "Ekran Görüntüleri",
    hint: "Screenshots",
    Icon: IconCamera,
  },
  { kind: "config", field: "config", label: "Config", hint: "Mod ayarları", Icon: IconFolder },
  { kind: "logs", field: "logs", label: "Loglar", hint: "Oyun logları", Icon: IconFolder },
  {
    kind: "crash-reports",
    field: "crashReports",
    label: "Çökme Raporları",
    hint: "Crash reports",
    Icon: IconFolder,
  },
];

function KindIcon({ kind, className }: { kind: string; className?: string }) {
  const tab = FOLDERS.find((folder) => folder.kind === kind);
  const Icon = tab?.Icon ?? IconFolder;
  return <Icon className={className} />;
}

/**
 * Profil kartina tiklaninca acilan pencere.
 * Profilin klasorlerini (mod, resource pack, shader, dunya...) listeler.
 */
export function ProfileBrowser({
  instance,
  onClose,
}: {
  instance: InstanceSummary | null;
  onClose: () => void;
}) {
  const [folders, setFolders] = useState<InstanceFolders | null>(null);
  const [kind, setKind] = useState("mods");
  const [entries, setEntries] = useState<FolderEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // --- Dogrudan indirme (Modrinth) ---
  const [showDownload, setShowDownload] = useState(false);
  const [dlQuery, setDlQuery] = useState("");
  const [dlHits, setDlHits] = useState<SearchHit[] | null>(null);
  const [dlLoading, setDlLoading] = useState(false);
  const [dlError, setDlError] = useState<string | null>(null);
  const [dlDetail, setDlDetail] = useState<ModProject | null>(null);
  const [dlVersions, setDlVersions] = useState<ModVersion[] | null>(null);
  const [dlDetailLoading, setDlDetailLoading] = useState(false);
  const [dlBusy, setDlBusy] = useState<string | null>(null);
  const [dlSuccess, setDlSuccess] = useState<string | null>(null);
  const [confirmTarget, setConfirmTarget] = useState<{
    project: ModProject;
    version: ModVersion;
  } | null>(null);
  const [confirmDeps, setConfirmDeps] = useState<DependencyPreviewItem[] | null>(null);
  const [confirmError, setConfirmError] = useState<string | null>(null);
  const [deleteEntry, setDeleteEntry] = useState<FolderEntry | null>(null);

  const instanceId = instance?.id ?? null;

  useEffect(() => {
    if (!instanceId) return;
    setFolders(null);
    setKind("mods");
    setEntries([]);
    setError(null);
    api
      .instanceFolders(instanceId)
      .then(setFolders)
      .catch((err) => setError(String(err)));
  }, [instanceId]);

  useEffect(() => {
    if (!instanceId) return;
    let cancelled = false;
    setLoading(true);
    setError(null);
    api
      .folderEntries(instanceId, kind)
      .then((list) => {
        if (!cancelled) setEntries(list);
      })
      .catch((err) => {
        if (!cancelled) setError(String(err));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [instanceId, kind]);

  // Klasor veya profil degisince indirme paneli sifirlanir.
  useEffect(() => {
    setShowDownload(false);
    setDlQuery("");
    setDlHits(null);
    setDlError(null);
    setDlDetail(null);
    setDlVersions(null);
    setDlSuccess(null);
    setConfirmTarget(null);
    setConfirmDeps(null);
    setConfirmError(null);
    setDeleteEntry(null);
  }, [instanceId, kind]);

  async function open(path: string) {
    try {
      await api.openFolder(path);
    } catch (err) {
      setError(String(err));
    }
  }

  async function remove(entry: FolderEntry) {
    if (!instanceId) return;
    setError(null);
    try {
      await api.folderDelete(instanceId, kind, entry.name);
      setEntries((previous) => previous.filter((item) => item.name !== entry.name));
      setDeleteEntry(null);
    } catch (err) {
      setError(String(err));
      setDeleteEntry(null);
    }
  }

  const downloadType = KIND_TO_TYPE[kind] ?? null;
  const downloadNoun = KIND_NOUN[kind] ?? "içerik";
  const isVanillaMod = downloadType === "mod" && (instance?.loader ?? "vanilla") === "vanilla";

  async function searchDownload(queryText: string) {
    if (!instance || !downloadType) return;
    setDlLoading(true);
    setDlError(null);
    setDlSuccess(null);
    try {
      const found = await api.modrinthSearch({
        query: queryText,
        projectType: downloadType,
        categories: [],
        gameVersion: instance.minecraftVersion,
        loader:
          downloadType === "mod" && instance.loader !== "vanilla" ? instance.loader : "",
        index: "relevance",
        limit: 24,
        offset: 0,
      });
      setDlHits(found.hits);
    } catch (err) {
      setDlError(String(err));
    } finally {
      setDlLoading(false);
    }
  }

  function toggleDownload() {
    const next = !showDownload;
    setShowDownload(next);
    if (next && dlHits === null && !dlLoading) {
      void searchDownload("");
    }
  }

  async function openDownloadDetail(hit: SearchHit) {
    if (!instance || !downloadType) return;
    setDlDetailLoading(true);
    setDlDetail(null);
    setDlVersions(null);
    setDlError(null);
    try {
      const project = await api.modrinthProject(hit.projectId);
      setDlDetail(project);
      const list = await api.modrinthVersions(
        project.id,
        instance.minecraftVersion,
        downloadType === "mod" && instance.loader !== "vanilla"
          ? instance.loader
          : undefined,
      );
      setDlVersions(list);
    } catch (err) {
      setDlError(String(err));
    } finally {
      setDlDetailLoading(false);
    }
  }

  async function requestInstallDownload(project: ModProject, ver: ModVersion) {
    if (!instanceId) return;
    setConfirmTarget({ project, version: ver });
    setConfirmDeps(null);
    setConfirmError(null);
    try {
      const deps = await api.modsDependencyPreview(instanceId, project.id, ver.id);
      setConfirmDeps(deps);
    } catch (err) {
      setConfirmError(String(err));
    }
  }

  async function installDownload(project: ModProject, ver: ModVersion) {
    if (!instanceId) return;
    setDlBusy(ver.id);
    setDlError(null);
    setDlSuccess(null);
    setConfirmError(null);
    try {
      const outcome = await api.modsInstall(instanceId, project.id, ver.id);
      const installedName = outcome.installed[0]?.name ?? project.title;
      setDlSuccess(`${installedName} kuruldu: ${outcome.message}`);
      setConfirmTarget(null);
      setConfirmDeps(null);
      setDlDetail(null);
      setDlVersions(null);
      // Yeni dosyayi listede goster.
      const list = await api.folderEntries(instanceId, kind);
      setEntries(list);
    } catch (err) {
      setDlError(String(err));
      setConfirmError(String(err));
    } finally {
      setDlBusy(null);
    }
  }

  const currentField = FOLDERS.find((folder) => folder.kind === kind)?.field ?? "mods";
  const currentPath = folders ? folders[currentField] : "";

  return (
    <>
    <Modal
      open={instance !== null}
      title={instance ? `${instance.name} · dosyalar` : "Dosyalar"}
      description={
        instance
          ? `${instance.minecraftVersion} · ${instance.gameDirectory}`
          : undefined
      }
      onClose={onClose}
      width="max-w-6xl"
      footer={
        <>
          <Button
            variant="subtle"
            disabled={!instance}
            onClick={() => instance && open(instance.gameDirectory)}
          >
            Oyun klasörünü aç
          </Button>
          <Button variant="ghost" onClick={onClose}>
            Kapat
          </Button>
        </>
      }
    >
      <div className="grid gap-5 md:grid-cols-[260px_1fr]">
        <div className="space-y-1">
          {FOLDERS.map((folder) => (
            <button
              key={folder.kind}
              type="button"
              onClick={() => setKind(folder.kind)}
              className={[
                "flex w-full items-center gap-2 rounded-lg border px-3 py-2 text-left transition",
                kind === folder.kind
                  ? "border-fade-500/30 bg-fade-500/10"
                  : "border-line-5 bg-bg-2 hover:border-line-10",
              ].join(" ")}
            >
              <KindIcon kind={folder.kind} className="h-4 w-4 shrink-0 text-fg-45" />
              <span className="min-w-0 flex-1">
                <span className="block truncate text-sm text-fg-80">
                  {folder.label}
                </span>
                <span className="block truncate text-[10px] text-fg-25">
                  {folder.hint}
                </span>
              </span>
            </button>
          ))}
        </div>

        <div className="min-w-0">
          <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
            <p className="truncate font-mono text-[10px] text-fg-25" title={currentPath}>
              {currentPath || "—"}
            </p>
            <div className="flex gap-2">
              {downloadType && (
                <Button
                  size="sm"
                  variant={showDownload ? "primary" : "subtle"}
                  icon={<IconDownload className="h-3.5 w-3.5" />}
                  disabled={isVanillaMod}
                  title={
                    isVanillaMod
                      ? "Vanilla profilde mod kullanılamaz. Fabric, Forge veya NeoForge profili kullanın."
                      : undefined
                  }
                  onClick={toggleDownload}
                >
                  {downloadNoun} indir
                </Button>
              )}
              <Button
                size="sm"
                variant="ghost"
                disabled={!currentPath}
                onClick={() => open(currentPath)}
              >
                Explorer'da aç
              </Button>
            </div>
          </div>

          {error && (
            <p className="mb-2 rounded-lg border border-danger-line bg-danger-bg px-3 py-2 text-[11px] text-danger">
              {error}
            </p>
          )}

          {isVanillaMod && (
            <p className="mb-2 rounded-lg border border-warn-line bg-warn-bg px-3 py-2 text-[11px] text-warn">
              Bu profil Vanilla. Mod indirip oyuna eklemek için Fabric, Forge veya
              NeoForge profili kullanın.
            </p>
          )}

          {showDownload && downloadType && (
            <div className="mb-3 rounded-xl border border-line-8 bg-bg-2 p-3">
              <form
                className="flex gap-2"
                onSubmit={(event) => {
                  event.preventDefault();
                  searchDownload(dlQuery);
                }}
              >
                <div className="relative flex-1">
                  <IconSearch className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-fg-30" />
                  <input
                    value={dlQuery}
                    onChange={(event) => setDlQuery(event.target.value)}
                    placeholder={`${downloadNoun} ara (ör. sodium, create…)`}
                    autoFocus
                    className="h-9 w-full rounded-lg border border-line-8 bg-ink-900 pl-9 pr-3 text-xs text-fg-90 outline-none transition placeholder:text-fg-25 focus:border-fade-400/60 focus:ring-2 focus:ring-fade-500/20"
                  />
                </div>
                <Button type="submit" size="sm" variant="primary" disabled={dlLoading}>
                  Ara
                </Button>
              </form>
              <p className="mt-2 text-[10px] text-fg-30">
                Kaynak: Modrinth · {instance?.minecraftVersion}
                {downloadType === "mod" && instance && instance.loader !== "vanilla"
                  ? ` · ${instance.loader}`
                  : ""}
                {downloadType === "mod" && instance?.loader === "vanilla"
                  ? " · yükleyici filtresiz"
                  : ""}
              </p>

              {dlError && (
                <p className="mt-2 rounded-lg border border-danger-line bg-danger-bg px-3 py-2 text-[11px] text-danger">
                  {dlError}
                </p>
              )}
              {dlSuccess && (
                <p className="mt-2 rounded-lg border border-line-8 bg-bg-5 px-3 py-2 text-[11px] text-fg-70">
                  {dlSuccess}
                </p>
              )}

              {dlLoading ? (
                <p className="mt-3 text-[11px] text-fg-30">Aranıyor…</p>
              ) : dlHits === null ? null : dlHits.length === 0 ? (
                <p className="mt-3 text-[11px] text-fg-30">
                  Sonuç bulunamadı. Arama sözcüğünü değiştirin.
                </p>
              ) : (
                <ul className="mt-3 max-h-80 space-y-1 overflow-y-auto pr-1">
                  {dlHits.map((hit) => (
                    <li key={hit.projectId} className="flex items-center gap-2 py-1">
                      {hit.iconUrl ? (
                        <img
                          src={hit.iconUrl}
                          alt=""
                          loading="lazy"
                          className="h-8 w-8 shrink-0 rounded-md bg-ink-800 object-cover"
                        />
                      ) : (
                        <div className="grid h-8 w-8 shrink-0 place-items-center rounded-md bg-ink-800 text-[10px] font-bold text-fg-40">
                          {initials(hit.title)}
                        </div>
                      )}
                      <div className="min-w-0 flex-1">
                        <p className="truncate text-xs text-fg-80" title={hit.title}>
                          {hit.title}
                        </p>
                        <p className="truncate text-[10px] text-fg-30">
                          {formatCount(hit.downloads)} indirme · {hit.author || "bilinmeyen yazar"}
                        </p>
                      </div>
                      <Button
                        size="sm"
                        variant="subtle"
                        onClick={() => openDownloadDetail(hit)}
                      >
                        Sürümler
                      </Button>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          )}

          {loading ? (
            <div className="h-40 animate-pulse rounded-xl bg-bg-5" />
          ) : entries.length === 0 ? (
            <EmptyState
              icon={<IconInbox className="h-7 w-7" />}
              title="Klasör boş"
              description="Bu profilde henüz dosya yok. Yukarıdaki indir düğmesinden içerik kurabilir veya oyunu bir kez başlatabilirsiniz."
            />
          ) : (
            <ul className="max-h-[62vh] divide-y divide-line-5 overflow-y-auto pr-1">
              {entries.map((entry) => (
                <li key={entry.name} className="flex items-center gap-3 py-2">
                  {entry.iconUrl ? (
                    <img
                      src={entry.iconUrl}
                      alt=""
                      loading="lazy"
                      className="h-10 w-10 shrink-0 rounded-lg border border-line-5 bg-ink-800 object-cover"
                    />
                  ) : (
                    <span className="grid h-10 w-10 shrink-0 place-items-center rounded-lg border border-line-5 bg-bg-3">
                      <KindIcon
                        kind={kind}
                        className={`h-4 w-4 ${entry.isDir ? "text-fade-300" : "text-fg-45"}`}
                      />
                    </span>
                  )}
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-xs text-fg-80" title={entry.displayName ?? entry.name}>
                      {entry.displayName ?? entry.name}
                    </p>
                    <p className="truncate text-[10px] text-fg-25">
                      {entry.displayName ? `${entry.name} · ` : ""}
                      {entry.isDir ? "klasör" : formatBytes(entry.size)}
                      {entry.modified ? ` · ${entry.modified}` : ""}
                    </p>
                  </div>
                  <Button size="sm" variant="ghost" onClick={() => open(entry.path)}>
                    Aç
                  </Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    aria-label={`${entry.name} sil`}
                    onClick={() => {
                      setError(null);
                      setDeleteEntry(entry);
                    }}
                    icon={<IconTrash className="h-3.5 w-3.5" />}
                  />
                </li>
              ))}
            </ul>
          )}
        </div>
      </div>
    </Modal>

    <Modal
      open={dlDetail !== null}
      title={dlDetail?.title ?? ""}
      description={dlDetail?.description}
      onClose={() => {
        setDlDetail(null);
        setDlVersions(null);
      }}
      width="max-w-2xl"
      footer={
        <Button
          variant="ghost"
          onClick={() => {
            setDlDetail(null);
            setDlVersions(null);
          }}
        >
          Kapat
        </Button>
      }
    >
      {dlDetail && (
        <div className="space-y-3">
          <div className="flex items-center gap-3">
            {dlDetail.iconUrl && (
              <img
                src={dlDetail.iconUrl}
                alt=""
                className="h-12 w-12 rounded-xl object-cover"
              />
            )}
            <div className="text-[11px] text-fg-40">
              <p>
                {formatCount(dlDetail.downloads)} indirme ·{" "}
                {formatCount(dlDetail.followers)} takipçi
              </p>
              <p className="mt-1">
                {dlDetail.loaders.join(", ") || "yükleyici yok"} ·{" "}
                {dlDetail.gameVersions.slice(0, 4).join(", ")}
              </p>
            </div>
          </div>

          {dlDetailLoading || !dlVersions ? (
            <p className="text-[11px] text-fg-30">Yükleniyor…</p>
          ) : isVanillaMod ? (
            <p className="text-[11px] text-warn">
              Bu profil Vanilla olduğu için mod öncelikle Fabric, Forge veya
              NeoForge profiline kurulmalıdır.
            </p>
          ) : dlVersions.length === 0 ? (
            <p className="text-[11px] text-warn">
              Seçili Minecraft sürümü ve yükleyici için sürüm yok.
            </p>
          ) : (
            <ul className="max-h-[52vh] space-y-2 overflow-y-auto pr-1">
              {dlVersions.slice(0, 25).map((item) => (
                <li
                  key={item.id}
                  className="flex items-center gap-3 rounded-lg border border-line-5 bg-bg-2 px-3 py-2"
                >
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-xs text-fg-80">
                      {item.name || item.versionNumber}
                    </p>
                    <p className="truncate text-[10px] text-fg-30">
                      {item.versionNumber} · {item.versionType} ·{" "}
                      {item.gameVersions.slice(0, 3).join(", ")} ·{" "}
                      {item.loaders.join(", ")}
                    </p>
                  </div>
                  <Button
                    size="sm"
                    variant="primary"
                    disabled={dlBusy === item.id}
                    onClick={() => requestInstallDownload(dlDetail, item)}
                  >
                    {dlBusy === item.id ? "Kuruluyor…" : "Kur"}
                  </Button>
                </li>
              ))}
            </ul>
          )}

          {dlError && (
            <p className="rounded-lg border border-danger-line bg-danger-bg px-3 py-2 text-[11px] text-danger">
              {dlError}
            </p>
          )}
        </div>
      )}
    </Modal>
    <Modal
      open={deleteEntry !== null}
      title={deleteEntry?.isDir ? "Klasörü sil" : "Dosyayı sil"}
      description={deleteEntry ? deleteEntry.displayName ?? deleteEntry.name : undefined}
      onClose={() => setDeleteEntry(null)}
      width="max-w-md"
      footer={
        <>
          <Button variant="ghost" onClick={() => setDeleteEntry(null)}>
            Vazgeç
          </Button>
          <Button
            variant="danger"
            onClick={() => deleteEntry && remove(deleteEntry)}
          >
            Sil
          </Button>
        </>
      }
    >
      <p className="text-xs leading-relaxed text-fg-55">
        {deleteEntry?.name} {deleteEntry?.isDir ? "klasörü içindeki her şeyle" : ""} silinecek.
        Bu işlem geri alınamaz.
      </p>
    </Modal>

    <Modal
      open={confirmTarget !== null}
      title="Kurulum onayı"
      description={
        confirmTarget
          ? `${confirmTarget.project.title} · ${confirmTarget.version.versionNumber}`
          : undefined
      }
      onClose={() => {
        setConfirmTarget(null);
        setConfirmDeps(null);
        setConfirmError(null);
      }}
      width="max-w-xl"
      footer={
        <>
          <Button
            variant="ghost"
            onClick={() => {
              setConfirmTarget(null);
              setConfirmDeps(null);
              setConfirmError(null);
            }}
          >
            Vazgeç
          </Button>
          <Button
            variant="primary"
            disabled={
              !confirmTarget ||
              confirmDeps === null ||
              dlBusy === confirmTarget.version.id
            }
            onClick={() =>
              confirmTarget &&
              installDownload(confirmTarget.project, confirmTarget.version)
            }
          >
            {dlBusy ? "Kuruluyor…" : "İndir ve kur"}
          </Button>
        </>
      }
    >
      <div className="space-y-3">
        <p className="text-xs leading-relaxed text-fg-55">
          {confirmTarget?.project.title} kurulacak. Zorunlu bağımlılıklar varsa
          onayla ile birlikte indirilir.
        </p>
        {confirmDeps === null && !confirmError ? (
          <p className="text-[11px] text-fg-30">Bağımlılıklar kontrol ediliyor…</p>
        ) : confirmDeps && confirmDeps.length === 0 ? (
          <p className="rounded-lg border border-line-5 bg-bg-2 px-3 py-2 text-[11px] text-fg-45">
            Bu sürümün zorunlu bağımlılığı yok.
          </p>
        ) : confirmDeps ? (
          <ul className="max-h-64 space-y-2 overflow-y-auto pr-1">
            {confirmDeps.map((dep, index) => (
              <li
                key={`${dep.projectId}-${dep.versionId}-${index}`}
                className="flex items-center gap-3 rounded-lg border border-line-5 bg-bg-2 px-3 py-2"
              >
                {dep.iconUrl ? (
                  <img
                    src={dep.iconUrl}
                    alt=""
                    className="h-9 w-9 shrink-0 rounded-md bg-ink-800 object-cover"
                  />
                ) : (
                  <div className="grid h-9 w-9 shrink-0 place-items-center rounded-md bg-ink-800 text-[10px] font-bold text-fg-40">
                    {initials(dep.title)}
                  </div>
                )}
                <div className="min-w-0 flex-1">
                  <p className="truncate text-xs text-fg-80" title={dep.title}>
                    {dep.title}
                  </p>
                  <p className="truncate text-[10px] text-fg-30">
                    {dep.versionNumber
                      ? `${dep.versionNumber} · `
                      : ""}
                    {dep.fileName || dep.slug || dep.projectId}
                  </p>
                </div>
                <span
                  className={`shrink-0 text-[10px] ${dep.alreadyInstalled ? "text-fade-300" : "text-fg-35"}`}
                >
                  {dep.alreadyInstalled
                    ? "Zaten kurulu"
                    : dep.resolved
                      ? "İndirilecek"
                      : "Kontrol edilemedi"}
                </span>
              </li>
            ))}
          </ul>
        ) : null}
        {confirmError && (
          <p className="rounded-lg border border-danger-line bg-danger-bg px-3 py-2 text-[11px] text-danger">
            {confirmError}
          </p>
        )}
      </div>
    </Modal>
    </>
  );
}
