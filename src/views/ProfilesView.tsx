import { useEffect, useState } from "react";
import { Badge } from "../components/ui/Badge";
import { Button } from "../components/ui/Button";
import { EmptyState } from "../components/ui/EmptyState";
import { Field, Input, Select } from "../components/ui/Field";
import { Modal } from "../components/ui/Modal";
import { InstallBar } from "../components/InstallBar";
import { ProfileBrowser } from "../components/ProfileBrowser";
import {
  IconCopy,
  IconDownload,
  IconFolder,
  IconLayers,
  IconPencil,
  IconPlay,
  IconPlus,
  IconRefresh,
  IconTrash,
} from "../components/icons";
import { PageShell } from "../components/PageShell";
import { api } from "../lib/api";
import { gradientFor, initials, isInstallActive, loaderLabel } from "../lib/format";
import type {
  AccountSummary,
  InstanceCopyInput,
  InstanceInput,
  InstanceSummary,
  InstallProgress,
  JavaInfo,
  LauncherSettings,
  VersionInfo,
} from "../types";

type Editor =
  | { mode: "create" }
  | { mode: "edit"; instance: InstanceSummary }
  | null;

// Surum listesi oturum boyunca onbellekte tutulur; her form acilisinda yeniden indirilmez.
let versionsCache: VersionInfo[] | null = null;

const RAM_STEP = 512;
const RAM_MIN = 512;
const RAM_MAX = 32768;

const LOADERS = [
  { value: "vanilla", label: "Vanilla (mod yok)" },
  { value: "fabric", label: "Fabric" },
  { value: "forge", label: "Forge" },
  { value: "neoforge", label: "NeoForge" },
];

function emptyInput(settings: LauncherSettings | null): InstanceInput {
  return {
    name: "",
    minecraftVersion: "",
    loader: "vanilla",
    loaderVersion: null,
    memoryMinMb: settings?.memoryMinMb ?? 1024,
    memoryMaxMb: settings?.memoryMaxMb ?? 4096,
    javaPath: settings?.javaPath ? settings.javaPath : null,
    gameDirectory: null,
  };
}

export function ProfilesView({
  instances,
  settings,
  accounts,
  loading,
  jobs,
  launching,
  onReload,
  onInstall,
  onCancel,
  onPlay,
}: {
  instances: InstanceSummary[];
  settings: LauncherSettings | null;
  accounts: AccountSummary[];
  loading: boolean;
  jobs: Record<string, InstallProgress>;
  launching: string | null;
  onReload: () => Promise<void>;
  onInstall: (id: string) => void;
  onCancel: (id: string) => void;
  onPlay: (id: string) => void;
}) {
  const [editor, setEditor] = useState<Editor>(null);
  const [form, setForm] = useState<InstanceInput>(emptyInput(settings));
  const [formError, setFormError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const [deleteTarget, setDeleteTarget] = useState<InstanceSummary | null>(null);
  const [browserTarget, setBrowserTarget] = useState<InstanceSummary | null>(null);

  const [copyTarget, setCopyTarget] = useState<InstanceSummary | null>(null);
  const [copyName, setCopyName] = useState("");
  const [copyMemory, setCopyMemory] = useState(true);
  const [copySettings, setCopySettings] = useState(true);

  const [versions, setVersions] = useState<VersionInfo[] | null>(null);
  const [versionsError, setVersionsError] = useState<string | null>(null);
  const [javaList, setJavaList] = useState<JavaInfo[]>([]);
  const [javaRequired, setJavaRequired] = useState<number | null>(null);

  // Java bilgisi form acildiginda bir kez yuklenir.
  useEffect(() => {
    if (!editor) return;
    api.javaList().then(setJavaList).catch(() => undefined);
  }, [editor]);

  useEffect(() => {
    if (!editor || !form.minecraftVersion) {
      setJavaRequired(null);
      return;
    }
    api
      .javaRequired(form.minecraftVersion)
      .then(setJavaRequired)
      .catch(() => setJavaRequired(null));
  }, [editor, form.minecraftVersion]);

  // Surum listesi gercek Mojang manifestinden gelir; ilk acilista bir kez indirilir.
  useEffect(() => {
    if (!editor || versions || versionsError) return;

    if (versionsCache) {
      setVersions(versionsCache);
      return;
    }

    let cancelled = false;
    api
      .minecraftVersions()
      .then((list) => {
        if (cancelled) return;
        versionsCache = list.versions.filter((version) => version.kind === "release");
        setVersions(versionsCache);
      })
      .catch((error) => {
        if (!cancelled) setVersionsError(String(error));
      });

    return () => {
      cancelled = true;
    };
  }, [editor, versions, versionsError]);

  function openCreate() {
    setForm(emptyInput(settings));
    setFormError(null);
    setEditor({ mode: "create" });
  }

  function openEdit(instance: InstanceSummary) {
    setForm({
      name: instance.name,
      minecraftVersion: instance.minecraftVersion,
      loader: instance.loader,
      loaderVersion: instance.loaderVersion,
      memoryMinMb: instance.memoryMinMb,
      memoryMaxMb: instance.memoryMaxMb,
      javaPath: instance.javaPath,
      gameDirectory: instance.gameDirectory,
    });
    setFormError(null);
    setEditor({ mode: "edit", instance });
  }

  async function submit() {
    setBusy(true);
    setFormError(null);
    const input = form;
    try {
      if (editor?.mode === "edit") {
        await api.updateInstance(editor.instance.id, input);
      } else {
        const created = await api.createInstance(input);
        if (settings && !settings.activeInstance) {
          await api.settingsSave({ ...settings, activeInstance: created.id });
        }
        setEditor(null);
        await onReload();
        // Profil olusunca kurulum hemen baslar.
        onInstall(created.id);
        return;
      }
      setEditor(null);
      await onReload();
    } catch (error) {
      setFormError(String(error));
    } finally {
      setBusy(false);
    }
  }

  async function confirmDelete() {
    if (!deleteTarget) return;
    setBusy(true);
    try {
      await api.deleteInstance(deleteTarget.id);
      if (settings?.activeInstance === deleteTarget.id) {
        await api.settingsSave({ ...settings, activeInstance: null });
      }
      setDeleteTarget(null);
      await onReload();
    } catch (error) {
      setFormError(String(error));
    } finally {
      setBusy(false);
    }
  }

  async function makeActive(instance: InstanceSummary) {
    if (!settings) return;
    try {
      await api.settingsSave({ ...settings, activeInstance: instance.id });
      await onReload();
    } catch (error) {
      setFormError(String(error));
    }
  }

  function openCopy(instance: InstanceSummary) {
    setCopyTarget(instance);
    setCopyName(`${instance.name} (kopya)`);
    setCopyMemory(true);
    setCopySettings(true);
    setFormError(null);
  }

  async function confirmCopy() {
    if (!copyTarget) return;
    const input: InstanceCopyInput = {
      sourceId: copyTarget.id,
      name: copyName,
      copyMemory,
      copySettings,
    };
    setBusy(true);
    setFormError(null);
    try {
      const created = await api.copyInstance(input);
      setCopyTarget(null);
      await onReload();
      if (!created.installed) {
        onInstall(created.id);
      }
    } catch (error) {
      setFormError(String(error));
    } finally {
      setBusy(false);
    }
  }

  async function openFolder(instance: InstanceSummary) {
    try {
      await api.openFolder(instance.gameDirectory);
    } catch (error) {
      setFormError(String(error));
    }
  }

  return (
    <PageShell
      title="Profiller"
      subtitle="Her profil kendi oyun klasöründe çalışır. Karta tıklayınca dosyaları görürsünüz."
      actions={
        <Button variant="primary" icon={<IconPlus />} onClick={openCreate}>
          Yeni profil
        </Button>
      }
    >
      {loading ? (
        <div className="grid gap-4 sm:grid-cols-2 2xl:grid-cols-3">
          {[0, 1, 2].map((index) => (
            <div key={index} className="h-48 animate-pulse rounded-2xl bg-bg-5" />
          ))}
        </div>
      ) : instances.length === 0 ? (
        <EmptyState
          icon={<IconLayers className="h-8 w-8" />}
          title="Henüz profil yok"
          description="Bir sürüm seçin. Profil oluşturulunca kurulum otomatik başlar."
          action={
            <Button variant="primary" icon={<IconPlus />} onClick={openCreate}>
              İlk profili oluştur
            </Button>
          }
        />
      ) : (
        <div className="grid gap-4 sm:grid-cols-2 2xl:grid-cols-3">
          {instances.map((instance) => {
            const job = jobs[instance.id];
            const running = Boolean(job && isInstallActive(job.phase));
            const isActive = instance.id === settings?.activeInstance;

            return (
              <article
                key={instance.id}
                role="button"
                tabIndex={0}
                onClick={() => setBrowserTarget(instance)}
                onKeyDown={(event) => {
                  if (event.key === "Enter") setBrowserTarget(instance);
                }}
                className="flex cursor-pointer flex-col rounded-2xl border border-line-5 bg-bg-3 p-4 text-left transition hover:border-line-10 hover:bg-bg-5"
              >
                <div className="flex items-start gap-3">
                  {instance.iconUrl ? (
                    <img
                      src={instance.iconUrl}
                      alt=""
                      className="h-11 w-11 shrink-0 rounded-xl object-cover"
                      style={{ imageRendering: "pixelated" }}
                    />
                  ) : (
                    <div
                      className={`grid h-11 w-11 shrink-0 place-items-center rounded-xl bg-gradient-to-br ${gradientFor(instance.name)} text-sm font-bold text-white`}
                      aria-hidden="true"
                    >
                      {initials(instance.name)}
                    </div>
                  )}
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-sm font-medium text-fg-strong">
                      {instance.name}
                    </p>
                    <p
                      className="mt-0.5 truncate text-[11px] text-fg-30"
                      title={instance.gameDirectory}
                    >
                      {instance.gameDirectory}
                    </p>
                  </div>
                  <div
                    className="flex shrink-0 items-center gap-0.5"
                    onClick={(event) => event.stopPropagation()}
                  >
                    <Button
                      size="sm"
                      variant="ghost"
                      aria-label={`${instance.name} klasörünü aç`}
                      title="Klasörü aç"
                      onClick={() => openFolder(instance)}
                      icon={<IconFolder className="h-3.5 w-3.5" />}
                    />
                    <Button
                      size="sm"
                      variant="ghost"
                      aria-label={`${instance.name} profilini düzenle`}
                      onClick={() => openEdit(instance)}
                      icon={<IconPencil className="h-3.5 w-3.5" />}
                    />
                    <Button
                      size="sm"
                      variant="ghost"
                      aria-label={`${instance.name} profilini kopyala`}
                      disabled={busy}
                      onClick={() => openCopy(instance)}
                      icon={<IconCopy className="h-3.5 w-3.5" />}
                    />
                    <Button
                      size="sm"
                      variant="ghost"
                      aria-label={`${instance.name} profilini sil`}
                      onClick={() => {
                        setFormError(null);
                        setDeleteTarget(instance);
                      }}
                      icon={<IconTrash className="h-3.5 w-3.5" />}
                    />
                  </div>
                </div>

                <div className="mt-3 flex flex-wrap gap-2">
                  <Badge tone="accent">{instance.minecraftVersion}</Badge>
                  <Badge>{loaderLabel(instance.loader)}</Badge>
                  {instance.loaderVersion && <Badge>{instance.loaderVersion}</Badge>}
                  <Badge tone={instance.installed ? "ok" : "warn"}>
                    {instance.installed ? "Kurulu" : "Kurulmadı"}
                  </Badge>
                  {isActive && <Badge tone="ok">Etkin</Badge>}
                </div>

                <div
                  className="mt-4 border-t border-line-5 pt-3"
                  onClick={(event) => event.stopPropagation()}
                >
                  {running ? (
                    <InstallBar job={job} onCancel={() => onCancel(instance.id)} />
                  ) : (
                    <>
                      <div className="flex items-center gap-2">
                        <Button
                          size="sm"
                          variant="primary"
                          className="flex-1"
                          icon={<IconPlay className="h-3.5 w-3.5" />}
                          disabled={
                            !instance.installed ||
                            launching === instance.id ||
                            accounts.length === 0
                          }
                          onClick={() => onPlay(instance.id)}
                        >
                          {launching === instance.id ? "Başlatılıyor…" : "Oyna"}
                        </Button>
                        <Button
                          size="sm"
                          variant={instance.installed ? "ghost" : "subtle"}
                          icon={
                            instance.installed ? (
                              <IconRefresh className="h-3.5 w-3.5" />
                            ) : (
                              <IconDownload className="h-3.5 w-3.5" />
                            )
                          }
                          onClick={() => onInstall(instance.id)}
                        >
                          {instance.installed
                            ? "Yeniden kur"
                            : job?.phase === "error"
                              ? "Tekrar dene"
                              : "Kur"}
                        </Button>
                        <Button
                          size="sm"
                          variant={isActive ? "ghost" : "subtle"}
                          disabled={isActive || !settings}
                          onClick={() => makeActive(instance)}
                        >
                          {isActive ? "Etkin" : "Etkin yap"}
                        </Button>
                      </div>

                      {job?.phase === "error" && (
                        <p className="mt-2 line-clamp-2 text-[11px] text-danger">
                          {job.message}
                        </p>
                      )}
                      {job?.phase === "cancelled" && (
                        <p className="mt-2 text-[11px] text-warn">
                          Kurulum iptal edildi.
                        </p>
                      )}
                    </>
                  )}
                </div>
              </article>
            );
          })}
        </div>
      )}

      {formError && !editor && !deleteTarget && (
        <p className="mt-4 rounded-lg border border-danger-line bg-danger-bg px-3 py-2 text-xs text-danger">
          {formError}
        </p>
      )}

      <Modal
        open={editor !== null}
        title={editor?.mode === "edit" ? "Profili düzenle" : "Yeni profil"}
        description="Profil oluşturulunca kurulum otomatik başlar."
        onClose={() => setEditor(null)}
        width="max-w-2xl"
        footer={
          <>
            <Button variant="ghost" onClick={() => setEditor(null)}>
              Vazgeç
            </Button>
            <Button
              variant="primary"
              onClick={submit}
              disabled={busy || form.name.trim() === "" || form.minecraftVersion === ""}
            >
              {busy ? "Kaydediliyor…" : "Kaydet"}
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <Field label="Profil adı" hint="Klasör adı da bu isimden oluşur.">
            <Input
              autoFocus
              value={form.name}
              maxLength={48}
              placeholder="Örnek: Hayatta Kalma"
              onChange={(event) => setForm({ ...form, name: event.target.value })}
            />
          </Field>

          <div className="grid grid-cols-2 gap-4">
            <Field
              label="Minecraft sürümü"
              hint={
                versionsError
                  ? "Sürüm listesi alınamadı, sürümü elle yazın."
                  : versions
                    ? `${versions.length} release sürüm`
                    : "Yükleniyor…"
              }
            >
              {versions ? (
                <Select
                  value={form.minecraftVersion}
                  onChange={(event) =>
                    setForm({ ...form, minecraftVersion: event.target.value })
                  }
                >
                  <option value="">Sürüm seçin</option>
                  {versions.map((version) => (
                    <option key={version.id} value={version.id}>
                      {version.id}
                    </option>
                  ))}
                </Select>
              ) : (
                <Input
                  value={form.minecraftVersion}
                  placeholder="1.21.1"
                  onChange={(event) =>
                    setForm({ ...form, minecraftVersion: event.target.value })
                  }
                />
              )}
            </Field>

            <Field label="Mod yükleyici">
              <Select
                value={form.loader}
                onChange={(event) =>
                  setForm({
                    ...form,
                    loader: event.target.value,
                    loaderVersion:
                      event.target.value === "vanilla" ? null : form.loaderVersion,
                  })
                }
              >
                {LOADERS.map((loader) => (
                  <option key={loader.value} value={loader.value}>
                    {loader.label}
                  </option>
                ))}
              </Select>
            </Field>
          </div>

          {form.loader !== "vanilla" && (
            <Field
              label="Yükleyici sürümü"
              hint="Boş bırakılırsa en son sürüm kurulur. Örnek Fabric: 0.16.9"
            >
              <Input
                value={form.loaderVersion ?? ""}
                placeholder="latest"
                onChange={(event) =>
                  setForm({ ...form, loaderVersion: event.target.value || null })
                }
              />
            </Field>
          )}

          <div className="rounded-lg border border-line-5 bg-bg-2 px-3 py-3">
            <p className="text-xs font-medium text-fg-55">
              Bu profilin RAM ayarı
            </p>
            <p className="mt-0.5 text-[11px] text-fg-30">
              Yeni profiller Ayarlar sayfasındaki değerle başlar. Buradan yalnızca
              bu profil için değiştirebilirsin.
            </p>
            <div className="mt-3 space-y-4">
              <div>
                <div className="flex items-center justify-between text-xs">
                  <span className="text-fg-55">Maksimum RAM</span>
                  <span className="font-mono text-fg-80">
                    {form.memoryMaxMb} MB
                  </span>
                </div>
                <input
                  type="range"
                  min={RAM_MIN}
                  max={RAM_MAX}
                  step={RAM_STEP}
                  value={form.memoryMaxMb}
                  onChange={(event) => {
                    const value = Number(event.target.value);
                    setForm({
                      ...form,
                      memoryMaxMb: value,
                      memoryMinMb: Math.min(form.memoryMinMb, value),
                    });
                  }}
                  className="mt-2 w-full"
                />
              </div>
              <div>
                <div className="flex items-center justify-between text-xs">
                  <span className="text-fg-55">Minimum RAM</span>
                  <span className="font-mono text-fg-80">
                    {form.memoryMinMb} MB
                  </span>
                </div>
                <input
                  type="range"
                  min={RAM_MIN}
                  max={Math.max(form.memoryMaxMb, RAM_MIN)}
                  step={RAM_STEP}
                  value={form.memoryMinMb}
                  onChange={(event) =>
                    setForm({ ...form, memoryMinMb: Number(event.target.value) })
                  }
                  className="mt-2 w-full"
                />
              </div>
            </div>
          </div>

          <Field
            label="Java çalışma zamanı"
            hint={
              javaRequired
                ? `Minecraft ${form.minecraftVersion} için Java ${javaRequired} önerilir. Boş seçenek otomatik seçimdir.`
                : "Boş bırakılırsa sürüme uygun Java otomatik seçilir."
            }
          >
            <Select
              value={form.javaPath ?? ""}
              onChange={(event) =>
                setForm({ ...form, javaPath: event.target.value || null })
              }
            >
              <option value="">Otomatik (sürüme uygun)</option>
              {javaList.map((java) => (
                <option key={java.path} value={java.path}>
                  Java {java.major} · {java.vendor} · {java.path}
                </option>
              ))}
              {form.javaPath &&
                !javaList.some((java) => java.path === form.javaPath) && (
                  <option value={form.javaPath}>Özel: {form.javaPath}</option>
                )}
            </Select>
          </Field>

          <Field
            label="Özel Java yolu"
            hint="Listede olmayan bir java.exe dosyasını elle yazın."
          >
            <Input
              value={form.javaPath ?? ""}
              placeholder="Otomatik"
              onChange={(event) =>
                setForm({ ...form, javaPath: event.target.value || null })
              }
            />
          </Field>

          <Field
            label="Profil klasörü"
            hint={
              editor?.mode === "edit"
                ? "Klasör oluşturulduktan sonra değiştirilemez."
                : "Boş bırakılırsa instances klasöründe profil adıyla oluşturulur."
            }
          >
            <Input
              value={form.gameDirectory ?? ""}
              placeholder="Otomatik (önerilen)"
              disabled={editor?.mode === "edit"}
              onChange={(event) =>
                setForm({ ...form, gameDirectory: event.target.value || null })
              }
            />
          </Field>

          {formError && (
            <p className="rounded-lg border border-danger-line bg-danger-bg px-3 py-2 text-xs text-danger">
              {formError}
            </p>
          )}
        </div>
      </Modal>

      <Modal
        open={copyTarget !== null}
        title="Profili kopyala"
        description="Yeni profil temiz oyun klasörüyle başlar. Aynı Minecraft ve yükleyici sürümü ortak kurulumdan kullanılır; dosyalar tekrar indirilmez."
        onClose={() => setCopyTarget(null)}
        footer={
          <>
            <Button variant="ghost" onClick={() => setCopyTarget(null)}>
              Vazgeç
            </Button>
            <Button variant="primary" onClick={confirmCopy} disabled={busy || copyName.trim() === ""}>
              {busy ? "Kopyalanıyor…" : "Profili kopyala"}
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <p className="rounded-lg border border-line-5 bg-bg-2 px-3 py-2 text-[11px] leading-relaxed text-fg-35">
            Kaynak: <span className="text-fg-strong">{copyTarget?.name}</span> ·{" "}
            Minecraft {copyTarget?.minecraftVersion} · {loaderLabel(copyTarget?.loader ?? "vanilla")}
            {copyTarget?.loaderVersion ? ` ${copyTarget.loaderVersion}` : ""}
          </p>

          <Field label="Yeni profil adı" hint="Klasör adı da bu isimden oluşur.">
            <Input
              autoFocus
              value={copyName}
              maxLength={48}
              placeholder="Örnek: Hayatta Kalma 2"
              onChange={(event) => setCopyName(event.target.value)}
            />
          </Field>

          <div className="space-y-2">
            <label className="flex items-start gap-2 text-xs text-fg-60">
              <input
                type="checkbox"
                className="mt-0.5"
                checked={copyMemory}
                onChange={(event) => setCopyMemory(event.target.checked)}
              />
              <span>
                RAM ayarlarını kopyala ({copyTarget?.memoryMinMb}–{copyTarget?.memoryMaxMb} MB)
                <span className="mt-0.5 block text-[11px] text-fg-25">
                  Kapalıysa Ayarlar sayfasındaki RAM kullanılır.
                </span>
              </span>
            </label>
            <label className="flex items-start gap-2 text-xs text-fg-60">
              <input
                type="checkbox"
                className="mt-0.5"
                checked={copySettings}
                onChange={(event) => setCopySettings(event.target.checked)}
              />
              <span>
                Genel profil ayarlarını kopyala (Java tercihi ve config klasörü)
                <span className="mt-0.5 block text-[11px] text-fg-25">
                  Kapalıysa Java tercihi Ayarlar'dan gelir, config kopyalanmaz.
                </span>
              </span>
            </label>
          </div>

          <p className="rounded-lg border border-line-5 bg-bg-2 px-3 py-2 text-[11px] leading-relaxed text-fg-35">
            Kopyalanmaz: mods, shaderpacks, resourcepacks, saves, screenshots, logs,
            crash-reports ve options.txt. Ortak Minecraft dosyaları merkezi kurulumdan
            kullanılır.
          </p>

          {formError && (
            <p className="rounded-lg border border-danger-line bg-danger-bg px-3 py-2 text-xs text-danger">
              {formError}
            </p>
          )}
        </div>
      </Modal>

      <Modal
        open={deleteTarget !== null}
        title="Profili sil"
        description="Profil ve oyun klasörü birlikte silinir."
        onClose={() => setDeleteTarget(null)}
        footer={
          <>
            <Button variant="ghost" onClick={() => setDeleteTarget(null)}>
              Vazgeç
            </Button>
            <Button variant="danger" onClick={confirmDelete} disabled={busy}>
              {busy ? "Siliniyor…" : "Sil"}
            </Button>
          </>
        }
      >
        <p className="text-sm text-fg-70">
          <span className="font-medium text-fg-strong">{deleteTarget?.name}</span> profili
          silinecek. Emin misiniz?
        </p>
        <p className="mt-3 rounded-lg border border-danger-line bg-danger-bg px-3 py-2 text-[11px] leading-relaxed text-danger">
          Oyun klasörü de silinecek: {deleteTarget?.gameDirectory}
        </p>

        {formError && (
          <p className="mt-3 rounded-lg border border-danger-line bg-danger-bg px-3 py-2 text-xs text-danger">
            {formError}
          </p>
        )}
      </Modal>

      <ProfileBrowser instance={browserTarget} onClose={() => setBrowserTarget(null)} />
    </PageShell>
  );
}
