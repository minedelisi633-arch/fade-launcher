import { useCallback, useEffect, useMemo, useState } from "react";
import { Badge } from "../components/ui/Badge";
import { Button } from "../components/ui/Button";
import { Card, SectionTitle } from "../components/ui/Card";
import { EmptyState } from "../components/ui/EmptyState";
import { Field, Select } from "../components/ui/Field";
import { Modal } from "../components/ui/Modal";
import {
  IconAlert,
  IconDownload,
  IconInbox,
  IconRefresh,
  IconSearch,
  IconTrash,
} from "../components/icons";
import { CopyButton } from "../components/CopyButton";
import { CurseForgeBrowser } from "../components/CurseForgeBrowser";
import { PageShell } from "../components/PageShell";
import { api, isTauri } from "../lib/api";
import { formatCount, initials } from "../lib/format";
import type {
  DependencyPreviewItem,
  InstanceSummary,
  InstalledContent,
  LauncherSettings,
  ModrinthTags,
  ModProject,
  ModSearchResult,
  ModVersion,
  ProjectType,
} from "../types";

const TABS: { type: ProjectType; label: string }[] = [
  { type: "mod", label: "Modlar" },
  { type: "modpack", label: "Modpack" },
  { type: "shader", label: "Shader" },
  { type: "resourcepack", label: "Resource Pack" },
];

const SORTS = [
  { value: "relevance", label: "İlgi" },
  { value: "downloads", label: "İndirme" },
  { value: "follows", label: "Popülerlik" },
  { value: "newest", label: "Yeni" },
  { value: "updated", label: "Güncel" },
];

const LOADERS = ["fabric", "forge", "neoforge", "quilt"];

// Etiketler oturum boyunca sabittir; sayfa her acildiginda yeniden istenmez.
let tagsCache: ModrinthTags | null = null;

export function ModsView({
  instances,
  settings,
  onReload,
}: {
  instances: InstanceSummary[];
  settings: LauncherSettings | null;
  onReload: () => Promise<void>;
}) {
  const [source, setSource] = useState<"modrinth" | "curseforge">("modrinth");
  const [tab, setTab] = useState<ProjectType>("mod");
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState("relevance");
  const [version, setVersion] = useState("");
  const [loader, setLoader] = useState("");
  const [category, setCategory] = useState<string | null>(null);

  const [profileId, setProfileId] = useState<string>(
    settings?.activeInstance ?? instances[0]?.id ?? "",
  );

  const [tags, setTags] = useState<ModrinthTags | null>(null);
  const [result, setResult] = useState<ModSearchResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [detail, setDetail] = useState<ModProject | null>(null);
  const [versions, setVersions] = useState<ModVersion[] | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [report, setReport] = useState<{
    title: string;
    message: string;
    warnings: string[];
    external?: string[];
    unsupported?: string[];
  } | null>(null);

  const [installed, setInstalled] = useState<InstalledContent[]>([]);
  const [installedLoading, setInstalledLoading] = useState(false);
  const [confirmTarget, setConfirmTarget] = useState<{
    project: ModProject;
    version: ModVersion;
  } | null>(null);
  const [confirmDeps, setConfirmDeps] = useState<DependencyPreviewItem[] | null>(null);
  const [confirmError, setConfirmError] = useState<string | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<InstalledContent | null>(null);
  const [updatingAll, setUpdatingAll] = useState<{
    done: number;
    total: number;
  } | null>(null);

  const profile = instances.find((item) => item.id === profileId) ?? null;

  // Ilk acilista profil ve etiketleri hazirla.
  useEffect(() => {
    if (!profileId && instances.length > 0) {
      setProfileId(settings?.activeInstance ?? instances[0].id);
    }
  }, [instances, settings, profileId]);

  useEffect(() => {
    if (!isTauri()) return;
    if (tagsCache) {
      setTags(tagsCache);
      return;
    }
    api
      .modrinthTags()
      .then((value) => {
        tagsCache = value;
        setTags(value);
      })
      .catch(() => undefined);
  }, []);

  // Profil degisince profil surumu ve yukleyicisi filtreye yazilir.
  useEffect(() => {
    if (!profile) return;
    setVersion(profile.minecraftVersion);
    setLoader(profile.loader === "vanilla" ? "" : profile.loader);
    setCategory(null);
  }, [profile?.id]);

  const loadInstalled = useCallback(async () => {
    if (!profileId || !isTauri()) return;
    setInstalledLoading(true);
    try {
      setInstalled(await api.modsList(profileId));
    } catch (err) {
      setError(String(err));
    } finally {
      setInstalledLoading(false);
    }
  }, [profileId]);

  useEffect(() => {
    loadInstalled();
  }, [loadInstalled]);

  const search = useCallback(
    async (offset = 0) => {
      if (!isTauri()) {
        setError("Arayüz önizlemesi: Modrinth araması Rust backend üzerinden çalışır.");
        return;
      }
      setLoading(true);
      setError(null);
      try {
        // Shader ve resource pack yukleyiciye bagli degildir.
        const effectiveLoader =
          tab === "mod" || tab === "modpack" ? loader : "";
        const found = await api.modrinthSearch({
          query,
          projectType: tab,
          categories: category ? [category] : [],
          gameVersion: version,
          loader: effectiveLoader,
          index: sort,
          limit: 24,
          offset,
        });
        setResult(found);
      } catch (err) {
        setError(String(err));
      } finally {
        setLoading(false);
      }
    },
    [query, tab, category, version, sort, loader],
  );

  // Her tus vurusunda istek atmak yerine yazma bitince arama yapilir.
  useEffect(() => {
    const timer = window.setTimeout(() => search(0), 350);
    return () => window.clearTimeout(timer);
  }, [search]);

  async function openDetail(projectId: string) {
    setDetailLoading(true);
    setDetail({
      id: projectId,
      slug: "",
      title: "Yükleniyor…",
      description: "",
      body: "",
      iconUrl: null,
      downloads: 0,
      followers: 0,
      categories: [],
      additionalCategories: [],
      loaders: [],
      gameVersions: [],
      projectType: tab,
      gallery: [],
      sourceUrl: null,
      issuesUrl: null,
    });
    setVersions(null);
    try {
      const project = await api.modrinthProject(projectId);
      setDetail(project);
      const list = await api.modrinthVersions(
        project.id,
        version,
        project.projectType === "mod" || project.projectType === "modpack"
          ? loader || undefined
          : undefined,
      );
      setVersions(list);
    } catch (err) {
      setError(String(err));
      setDetail(null);
    } finally {
      setDetailLoading(false);
    }
  }

  async function requestInstall(project: ModProject, ver: ModVersion) {
    if (!profile) {
      setError("Önce bir profil seçin.");
      return;
    }
    if (project.projectType === "modpack") {
      void install(project, ver);
      return;
    }
    setConfirmTarget({ project, version: ver });
    setConfirmDeps(null);
    setConfirmError(null);
    try {
      const deps = await api.modsDependencyPreview(profile.id, project.id, ver.id);
      setConfirmDeps(deps);
    } catch (err) {
      setConfirmError(String(err));
    }
  }

  async function install(project: ModProject, ver: ModVersion) {
    if (!profile) {
      setError("Önce bir profil seçin.");
      return;
    }
    setBusy(ver.id);
    setError(null);
    try {
      if (project.projectType === "modpack") {
        const outcome = await api.modpackInstall(profile.id, ver.id);
        setReport({
          title: `${outcome.name} kuruldu`,
          message: outcome.message,
          warnings: outcome.warnings,
          external: outcome.skippedExternal,
          unsupported: outcome.skippedUnsupported,
        });
      } else {
        const outcome = await api.modsInstall(profile.id, project.id, ver.id);
        setReport({
          title: `${project.title} kuruldu`,
          message: outcome.message,
          warnings: outcome.warnings,
        });
      }
      setConfirmTarget(null);
      setConfirmDeps(null);
      await loadInstalled();
      await onReload();
    } catch (err) {
      setConfirmError(String(err));
      if (!confirmTarget) setError(String(err));
    } finally {
      setBusy(null);
    }
  }

  async function toggle(item: InstalledContent) {
    setBusy(item.id);
    try {
      const updated = await api.modsToggle(item.id, !item.enabled);
      setInstalled((previous) =>
        previous.map((entry) => (entry.id === updated.id ? updated : entry)),
      );
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(null);
    }
  }

  async function updateItem(item: InstalledContent) {
    setBusy(item.id);
    try {
      const outcome = await api.modsUpdate(item.id);
      setReport({
        title: `${item.name} güncellendi`,
        message: outcome.message,
        warnings: outcome.warnings,
      });
      await loadInstalled();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(null);
    }
  }

  async function updateAll() {
    const targets = installed.filter(
      (item) => !item.projectId.startsWith("file:"),
    );
    if (targets.length === 0) return;
    setError(null);
    setUpdatingAll({ done: 0, total: targets.length });
    let updated = 0;
    let failed = 0;
    const warnings: string[] = [];
    for (const [index, item] of targets.entries()) {
      setBusy(item.id);
      setUpdatingAll({ done: index, total: targets.length });
      try {
        const outcome = await api.modsUpdate(item.id);
        updated += 1;
        for (const warning of outcome.warnings) {
          warnings.push(`${item.name}: ${warning}`);
        }
      } catch (err) {
        failed += 1;
        warnings.push(`${item.name}: ${String(err)}`);
      } finally {
        setBusy(null);
      }
      setUpdatingAll({ done: index + 1, total: targets.length });
    }
    setUpdatingAll(null);
    await loadInstalled();
    setReport({
      title: "Toplu güncelleme tamamlandı",
      message:
        failed > 0
          ? `${updated} içerik güncellendi, ${failed} içerik güncellenemedi.`
          : `${updated} içerik güncellendi.`,
      warnings,
    });
  }

  async function confirmRemove() {
    if (!deleteTarget) return;
    const item = deleteTarget;
    setBusy(item.id);
    try {
      await api.modsDelete(item.id, true);
      setDeleteTarget(null);
      await loadInstalled();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(null);
    }
  }

  const categoryOptions = useMemo(() => {
    if (!tags) return [];
    return tags.categories
      .filter((tag) => tag.projectType === tab)
      .map((tag) => tag.name)
      .filter((name, index, all) => all.indexOf(name) === index)
      .slice(0, 14);
  }, [tags, tab]);

  const versionOptions = useMemo(() => {
    if (!tags) return [];
    const list = tags.gameVersions
      .filter((item) => item.versionType === "release" && item.major)
      .map((item) => item.version)
      .slice(0, 40);
    if (version && !list.includes(version)) {
      list.unshift(version);
    }
    return list;
  }, [tags, version]);

  const sourceSwitch = (
    <div className="flex items-center gap-1 rounded-lg bg-ink-900/70 p-1">
      {(["modrinth", "curseforge"] as const).map((value) => (
        <button
          key={value}
          type="button"
          onClick={() => setSource(value)}
          className={[
            "rounded-md px-3 py-1.5 text-xs font-medium transition",
            source === value
              ? "bg-fade-500/15 text-fade-200"
              : "text-fg-40 hover:text-fg-70",
          ].join(" ")}
        >
          {value === "modrinth" ? "Modrinth" : "CurseForge"}
        </button>
      ))}
    </div>
  );

  const installedCard = (
    <Card className="mt-6 p-5">
      <SectionTitle
        title={`Kurulu içerik${profile ? ` · ${profile.name}` : ""}`}
        hint="Aktif/pasif durumu, güncelleme ve silme."
        action={
          <div className="flex items-center gap-1.5">
            <Button
              size="sm"
              variant="ghost"
              icon={<IconRefresh className="h-3.5 w-3.5" />}
              onClick={() => void updateAll()}
              disabled={
                updatingAll !== null ||
                !installed.some((item) => !item.projectId.startsWith("file:"))
              }
            >
              {updatingAll
                ? `Güncelleniyor… (${updatingAll.done}/${updatingAll.total})`
                : "Tümünü güncelle"}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              icon={<IconRefresh className="h-3.5 w-3.5" />}
              onClick={loadInstalled}
              disabled={!profileId || updatingAll !== null}
            >
              Yenile
            </Button>
          </div>
        }
      />

      {installed.length === 0 ? (
        <p className="py-4 text-center text-xs text-fg-30">
          Bu profilde kayıtlı içerik yok.
        </p>
      ) : (
        <ul className="divide-y divide-line-5">
          {installed.map((item) => (
            <li key={item.id} className="flex items-center gap-3 py-3">
              {item.iconUrl ? (
                <img
                  src={item.iconUrl}
                  alt=""
                  className="h-8 w-8 shrink-0 rounded-md object-cover"
                />
              ) : (
                <div className="grid h-8 w-8 shrink-0 place-items-center rounded-md bg-bg-5 text-[10px] text-fg-40">
                  {initials(item.name)}
                </div>
              )}
              <div className="min-w-0 flex-1">
                <p className="truncate text-xs text-fg-80">{item.name}</p>
                <p className="truncate text-[11px] text-fg-30">
                  {item.projectType} · {item.versionNumber} · {item.filename}
                </p>
              </div>
              <Badge tone={item.enabled ? "ok" : "warn"}>
                {item.enabled ? "Aktif" : "Pasif"}
              </Badge>
              <Button
                size="sm"
                variant="ghost"
                disabled={busy === item.id}
                onClick={() => toggle(item)}
              >
                {item.enabled ? "Pasif yap" : "Aktif yap"}
              </Button>
              <Button
                size="sm"
                variant="ghost"
                disabled={
                  busy === item.id ||
                  updatingAll !== null ||
                  item.projectId.startsWith("file:")
                }
                onClick={() => updateItem(item)}
              >
                Güncelle
              </Button>
              <Button
                size="sm"
                variant="ghost"
                aria-label={`${item.name} sil`}
                disabled={busy === item.id}
                onClick={() => setDeleteTarget(item)}
                icon={<IconTrash className="h-3.5 w-3.5" />}
              />
            </li>
          ))}
        </ul>
      )}
    </Card>
  );

  if (source === "curseforge") {
    return (
      <PageShell
        title="Modlar"
        subtitle="CurseForge üzerinden mod, shader ve resource pack bulun ve kurun."
        actions={sourceSwitch}
      >
        <div className="mb-4 flex flex-wrap items-center gap-2">
          {TABS.map((item) => (
            <button
              key={item.type}
              type="button"
              onClick={() => setTab(item.type)}
              className={[
                "rounded-lg px-3 py-1.5 text-xs font-medium transition",
                tab === item.type
                  ? "bg-fade-500/15 text-fade-200"
                  : "bg-bg-3 text-fg-40 hover:text-fg-70",
              ].join(" ")}
            >
              {item.label}
            </button>
          ))}
          <div className="ml-auto flex flex-wrap gap-2">
            <Select
              value={profileId}
              onChange={(event) => setProfileId(event.target.value)}
              className="!w-auto !py-1.5 !text-xs"
              aria-label="Profil seç"
            >
              {instances.length === 0 && <option value="">Profil yok</option>}
              {instances.map((item) => (
                <option key={item.id} value={item.id}>
                  {item.name} · {item.minecraftVersion}
                </option>
              ))}
            </Select>
            <Select
              value={sort}
              onChange={(event) => setSort(event.target.value)}
              className="!w-auto !py-1.5 !text-xs"
              aria-label="Sıralama"
            >
              {SORTS.map((item) => (
                <option key={item.value} value={item.value}>
                  {item.label}
                </option>
              ))}
            </Select>
          </div>
        </div>

        {profile &&
          profile.loader === "vanilla" &&
          (tab === "mod" || tab === "modpack") && (
            <p className="mb-4 rounded-lg border border-warn-line bg-warn-bg px-3 py-2 text-[11px] text-warn">
              {profile.name} profili Vanilla. Mod veya modpack kurmak için
              Fabric, Forge ya da NeoForge profili seçin.
            </p>
          )}

        <CurseForgeBrowser
          profile={profile}
          tab={tab}
          version={version}
          loader={loader}
          sort={sort}
          onInstalled={async () => {
            await loadInstalled();
            await onReload();
          }}
        />

        {installedCard}
      </PageShell>
    );
  }

  return (
    <PageShell
      title="Modlar"
      subtitle="Modrinth üzerinden mod, modpack, shader ve resource pack bulun ve kurun."
      actions={sourceSwitch}
    >
      <div className="mb-5 grid gap-3 lg:grid-cols-[1fr_240px_auto]">
        <form
          className="flex gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            search(0);
          }}
        >
          <div className="relative flex-1">
            <IconSearch className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-fg-30" />
            <input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Ara: sodium, create, iris…"
              className="h-10 w-full rounded-lg border border-line-8 bg-ink-900 pl-9 pr-3 text-sm text-fg-90 outline-none transition placeholder:text-fg-25 focus:border-fade-400/60 focus:ring-2 focus:ring-fade-500/20"
            />
          </div>
          <Button type="submit" variant="primary" disabled={loading}>
            Ara
          </Button>
        </form>

        <Select
          value={profileId}
          onChange={(event) => setProfileId(event.target.value)}
          aria-label="Profil seç"
        >
          {instances.length === 0 && <option value="">Profil yok</option>}
          {instances.map((item) => (
            <option key={item.id} value={item.id}>
              {item.name} · {item.minecraftVersion} · {item.loader}
            </option>
          ))}
        </Select>

        <Button variant="subtle" onClick={loadInstalled} disabled={!profileId || installedLoading}>
          Kurulu içerik
        </Button>
      </div>

      <div className="mb-4 flex flex-wrap items-center gap-2">
        {TABS.map((item) => (
          <button
            key={item.type}
            type="button"
            onClick={() => {
              setTab(item.type);
              setCategory(null);
            }}
            className={[
              "rounded-lg px-3 py-1.5 text-xs font-medium transition",
              tab === item.type
                ? "bg-fade-500/15 text-fade-200"
                : "bg-bg-3 text-fg-40 hover:text-fg-70",
            ].join(" ")}
          >
            {item.label}
          </button>
        ))}

        <div className="ml-auto flex flex-wrap gap-2">
          <Select
            value={sort}
            onChange={(event) => setSort(event.target.value)}
            className="!w-auto !py-1.5 !text-xs"
            aria-label="Sıralama"
          >
            {SORTS.map((item) => (
              <option key={item.value} value={item.value}>
                {item.label}
              </option>
            ))}
          </Select>
          <Select
            value={version}
            onChange={(event) => setVersion(event.target.value)}
            className="!w-auto !py-1.5 !text-xs"
            aria-label="Minecraft sürümü"
          >
            <option value="">Tüm sürümler</option>
            {versionOptions.map((item) => (
              <option key={item} value={item}>
                {item}
              </option>
            ))}
          </Select>
          {(tab === "mod" || tab === "modpack") && (
            <Select
              value={loader}
              onChange={(event) => setLoader(event.target.value)}
              className="!w-auto !py-1.5 !text-xs"
              aria-label="Mod loader"
            >
              <option value="">Tüm yükleyiciler</option>
              {LOADERS.map((item) => (
                <option key={item} value={item}>
                  {item}
                </option>
              ))}
            </Select>
          )}
        </div>
      </div>

      {categoryOptions.length > 0 && (
        <div className="mb-4 flex flex-wrap gap-1.5">
          {categoryOptions.map((item) => (
            <button
              key={item}
              type="button"
              onClick={() => setCategory((current) => (current === item ? null : item))}
              className={[
                "rounded-md px-2 py-1 text-[10px] transition",
                category === item
                  ? "bg-fade-500/20 text-fade-200"
                  : "bg-bg-5 text-fg-40 hover:text-fg-70",
              ].join(" ")}
            >
              {item}
            </button>
          ))}
        </div>
      )}

      {error && (
        <div className="mb-4 flex items-start gap-3 rounded-xl border border-danger-line bg-danger-bg px-4 py-3">
          <IconAlert className="mt-0.5 h-4 w-4 shrink-0 text-danger" />
          <p className="flex-1 text-[11px] text-danger">{error}</p>
          <CopyButton text={error} />
        </div>
      )}

      {profile && (
        <p className="mb-3 text-[11px] text-fg-30">
          Hedef profil: <span className="text-fg-60">{profile.name}</span> ·{" "}
          {profile.minecraftVersion} · {profile.loader}
          {!profile.installed && " · kurulmadı"}
        </p>
      )}

      {profile &&
        profile.loader === "vanilla" &&
        (tab === "mod" || tab === "modpack") && (
          <p className="mb-4 rounded-lg border border-warn-line bg-warn-bg px-3 py-2 text-[11px] text-warn">
            {profile.name} profili Vanilla. Mod veya modpack kurmak için
            Fabric, Forge ya da NeoForge profili seçin.
          </p>
        )}

      {(loading || (!result && !error)) && (
        <div className="grid gap-4 md:grid-cols-2 2xl:grid-cols-3">
          {[0, 1, 2, 3, 4, 5].map((index) => (
            <div key={index} className="h-36 animate-pulse rounded-2xl bg-bg-5" />
          ))}
        </div>
      )}

      {!loading && result && result.hits.length === 0 && (
        <EmptyState
          icon={<IconInbox className="h-8 w-8" />}
          title="Sonuç bulunamadı"
          description="Filtreleri veya arama sözcüğünü değiştirin."
        />
      )}

      {!loading && result && result.hits.length > 0 && (
        <>
          <p className="mb-3 text-[11px] uppercase tracking-[0.16em] text-fg-25">
            {result.query ? `"${result.query}" sonuçları` : "En çok indirilenler"}
            <span className="ml-2 text-fg-20">({formatCount(result.totalHits)})</span>
          </p>

          <div className="grid gap-4 md:grid-cols-2 2xl:grid-cols-3">
            {result.hits.map((hit) => (
              <article
                key={hit.projectId}
                className="flex flex-col rounded-2xl border border-line-5 bg-bg-3 p-4 transition hover:border-line-10 hover:bg-bg-5"
              >
                <div className="flex items-start gap-3">
                  {hit.iconUrl ? (
                    <img
                      src={hit.iconUrl}
                      alt=""
                      loading="lazy"
                      className="h-12 w-12 shrink-0 rounded-lg bg-ink-800 object-cover"
                    />
                  ) : (
                    <div className="grid h-12 w-12 shrink-0 place-items-center rounded-lg bg-ink-800 text-xs font-bold text-fg-40">
                      {initials(hit.title)}
                    </div>
                  )}
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-sm font-medium text-fg-strong" title={hit.title}>
                      {hit.title}
                    </p>
                    <p className="mt-0.5 truncate text-[11px] text-fg-35">
                      {hit.author || "Bilinmeyen yazar"}
                    </p>
                    <p className="mt-1 flex items-center gap-3 text-[11px] text-fg-30">
                      <span className="flex items-center gap-1">
                        <IconDownload className="h-3 w-3" />
                        {formatCount(hit.downloads)}
                      </span>
                      <span>{formatCount(hit.follows)} takipçi</span>
                    </p>
                  </div>
                </div>

                <p className="mt-3 line-clamp-2 min-h-[2.5rem] text-xs leading-relaxed text-fg-40">
                  {hit.description}
                </p>

                <div className="mt-3 flex flex-wrap gap-1.5">
                  {hit.categories.slice(0, 3).map((item) => (
                    <span
                      key={item}
                      className="rounded-md bg-bg-5 px-1.5 py-0.5 text-[10px] text-fg-40"
                    >
                      {item}
                    </span>
                  ))}
                </div>

                <div className="mt-4 border-t border-line-5 pt-3">
                  <Button
                    size="sm"
                    variant="subtle"
                    className="w-full"
                    onClick={() => openDetail(hit.projectId)}
                  >
                    Detay ve sürümler
                  </Button>
                </div>
              </article>
            ))}
          </div>

          <div className="mt-5 flex items-center justify-between text-xs text-fg-35">
            <span>
              {result.offset + 1}–{Math.min(result.offset + 24, result.totalHits)} /{" "}
              {formatCount(result.totalHits)}
            </span>
            <div className="flex gap-2">
              <Button
                size="sm"
                variant="ghost"
                disabled={result.offset === 0 || loading}
                onClick={() => search(Math.max(0, result.offset - 24))}
              >
                Önceki
              </Button>
              <Button
                size="sm"
                variant="ghost"
                disabled={result.offset + 24 >= result.totalHits || loading}
                onClick={() => search(result.offset + 24)}
              >
                Sonraki
              </Button>
            </div>
          </div>
        </>
      )}

      {installedCard}

      <Modal
        open={detail !== null}
        title={detail?.title ?? ""}
        description={detail?.description}
        onClose={() => setDetail(null)}
        width="max-w-3xl"
        footer={
          <Button variant="ghost" onClick={() => setDetail(null)}>
            Kapat
          </Button>
        }
      >
        {detail && (
          <div className="space-y-4">
            <div className="flex items-center gap-3">
              {detail.iconUrl && (
                <img
                  src={detail.iconUrl}
                  alt=""
                  className="h-14 w-14 rounded-xl object-cover"
                />
              )}
              <div className="text-[11px] text-fg-40">
                <p>
                  {formatCount(detail.downloads)} indirme · {formatCount(detail.followers)}{" "}
                  takipçi
                </p>
                <p className="mt-1">
                  {detail.loaders.join(", ") || "yükleyici yok"} ·{" "}
                  {detail.gameVersions.slice(0, 4).join(", ")}
                </p>
              </div>
            </div>

            {detail.body && (
              <div className="max-h-40 overflow-y-auto whitespace-pre-wrap rounded-lg bg-ink-900/60 p-3 text-[11px] leading-relaxed text-fg-45">
                {detail.body.slice(0, 2400)}
              </div>
            )}

            <div>
              <p className="mb-2 text-xs font-medium text-fg-60">
                {tab === "modpack" ? "Modpack sürümleri" : "Uyumlu sürümler"}
              </p>
              {detailLoading || !versions ? (
                <p className="text-[11px] text-fg-30">Yükleniyor…</p>
              ) : versions.length === 0 ? (
                <p className="text-[11px] text-warn">
                  Seçili Minecraft sürümü ve yükleyici için sürüm yok.
                </p>
              ) : (
                <ul className="max-h-64 space-y-2 overflow-y-auto pr-1">
                  {versions.slice(0, 25).map((item) => (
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
                        disabled={busy === item.id || !profile}
                        onClick={() => requestInstall(detail, item)}
                      >
                        {busy === item.id
                          ? "Kuruluyor…"
                          : tab === "modpack"
                            ? "Pack kur"
                            : "Kur"}
                      </Button>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          </div>
        )}
      </Modal>

      <Modal
        open={deleteTarget !== null}
        title="İçeriği sil"
        description={deleteTarget?.name}
        onClose={() => setDeleteTarget(null)}
        width="max-w-md"
        footer={
          <>
            <Button
              variant="ghost"
              disabled={deleteTarget !== null && busy === deleteTarget.id}
              onClick={() => setDeleteTarget(null)}
            >
              Vazgeç
            </Button>
            <Button
              variant="danger"
              disabled={deleteTarget !== null && busy === deleteTarget.id}
              onClick={confirmRemove}
            >
              {deleteTarget !== null && busy === deleteTarget.id
                ? "Siliniyor…"
                : "Sil"}
            </Button>
          </>
        }
      >
        <p className="text-xs leading-relaxed text-fg-55">
          {deleteTarget?.filename} dosyası profilden kaldırılacak. Bu işlem geri
          alınamaz.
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
                !confirmTarget || confirmDeps === null || busy === confirmTarget.version.id
              }
              onClick={() => confirmTarget && install(confirmTarget.project, confirmTarget.version)}
            >
              {busy ? "Kuruluyor…" : "İndir ve kur"}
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
                    <img src={dep.iconUrl} alt="" className="h-9 w-9 rounded-md bg-ink-800 object-cover" />
                  ) : (
                    <div className="grid h-9 w-9 place-items-center rounded-md bg-ink-800 text-[10px] font-bold text-fg-40">
                      {initials(dep.title)}
                    </div>
                  )}
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-xs text-fg-80">{dep.title}</p>
                    <p className="truncate text-[10px] text-fg-30">
                      {dep.versionNumber ? `${dep.versionNumber} · ` : ""}{dep.fileName || dep.slug || dep.projectId}
                    </p>
                  </div>
                  <span className={`text-[10px] ${dep.alreadyInstalled ? "text-fade-300" : "text-fg-35"}`}>
                    {dep.alreadyInstalled ? "Zaten kurulu" : dep.resolved ? "İndirilecek" : "Kontrol edilemedi"}
                  </span>
                </li>
              ))}
            </ul>
          ) : null}
          {confirmError && (
            <div className="flex items-start gap-2 rounded-lg border border-danger-line bg-danger-bg px-3 py-2">
              <p className="flex-1 text-[11px] text-danger">{confirmError}</p>
              <CopyButton text={confirmError} />
            </div>
          )}
        </div>
      </Modal>

      <Modal
        open={report !== null}
        title={report?.title ?? ""}
        onClose={() => setReport(null)}
        width="max-w-xl"
        footer={
          <Button variant="primary" onClick={() => setReport(null)}>
            Tamam
          </Button>
        }
      >
        {report && (
          <div className="space-y-3 text-[11px] leading-relaxed text-fg-50">
            <p className="text-fg-70">{report.message}</p>
            {report.warnings.length > 0 && (
              <ul className="max-h-40 space-y-1 overflow-y-auto rounded-lg bg-warn-bg p-2 text-warn">
                {report.warnings.map((warning) => (
                  <li key={warning}>· {warning}</li>
                ))}
              </ul>
            )}
            {report.external && report.external.length > 0 && (
              <div>
                <p className="text-warn">
                  Harici indirme gerektiren dosyalar ({report.external.length}):
                </p>
                <ul className="mt-1 max-h-24 overflow-y-auto text-fg-35">
                  {report.external.slice(0, 20).map((item) => (
                    <li key={item}>· {item}</li>
                  ))}
                </ul>
              </div>
            )}
            {report.unsupported && report.unsupported.length > 0 && (
              <div>
                <p className="text-warn">
                  İstemcide desteklenmeyen dosyalar ({report.unsupported.length}):
                </p>
                <ul className="mt-1 max-h-24 overflow-y-auto text-fg-35">
                  {report.unsupported.slice(0, 20).map((item) => (
                    <li key={item}>· {item}</li>
                  ))}
                </ul>
              </div>
            )}
          </div>
        )}
      </Modal>

      {report === null && result === null && (
        <Field label="İpucu">
          <p className="text-[11px] text-fg-25">
            Profil seçiliyken kurulum, profilin Minecraft sürümü ve mod yükleyicisi
            ile uyumlu en yeni sürümü kullanır.
          </p>
        </Field>
      )}
    </PageShell>
  );
}
