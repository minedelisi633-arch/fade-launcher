import { useCallback, useEffect, useState } from "react";
import { Badge } from "./ui/Badge";
import { Button } from "./ui/Button";
import { EmptyState } from "./ui/EmptyState";
import { Modal } from "./ui/Modal";
import { CopyButton } from "./CopyButton";
import { IconAlert, IconDownload, IconInbox, IconSearch } from "./icons";
import { api, isTauri } from "../lib/api";
import { formatBytes, formatCount, initials } from "../lib/format";
import type {
  CurseForgeFile,
  CurseForgeHit,
  CurseForgeSearchResult,
  InstanceSummary,
  ProjectType,
} from "../types";

/**
 * CurseForge arama ve kurulum paneli.
 * API anahtarı bu panelden girilir; anahtar yoksa panel bunu soyler ve form gosterir.
 */
export function CurseForgeBrowser({
  profile,
  tab,
  version,
  loader,
  sort,
  onInstalled,
}: {
  profile: InstanceSummary | null;
  tab: ProjectType;
  version: string;
  loader: string;
  sort: string;
  onInstalled: () => Promise<void> | void;
}) {
  const [query, setQuery] = useState("");
  const [result, setResult] = useState<CurseForgeSearchResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [hasKey, setHasKey] = useState<boolean | null>(null);
  const [keyInput, setKeyInput] = useState("");
  const [keyBusy, setKeyBusy] = useState(false);
  const [keyError, setKeyError] = useState<string | null>(null);
  const [showKeyForm, setShowKeyForm] = useState(false);

  const [detail, setDetail] = useState<CurseForgeHit | null>(null);
  const [files, setFiles] = useState<CurseForgeFile[] | null>(null);
  const [filesLoading, setFilesLoading] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [report, setReport] = useState<{
    title: string;
    message: string;
    warnings: string[];
  } | null>(null);

  useEffect(() => {
    if (!isTauri()) return;
    api
      .curseforgeStatus()
      .then((status) => setHasKey(status.hasKey))
      .catch(() => setHasKey(false));
  }, []);

  const search = useCallback(
    async (offset = 0) => {
      if (!isTauri() || !hasKey) return;
      setLoading(true);
      setError(null);
      try {
        const found = await api.curseforgeSearch({
          query,
          projectType: tab,
          gameVersion: version,
          loader,
          index: sort,
          offset,
          limit: 24,
        });
        setResult(found);
      } catch (err) {
        setError(String(err));
      } finally {
        setLoading(false);
      }
    },
    [query, tab, version, loader, sort, hasKey],
  );

  useEffect(() => {
    if (!hasKey) return;
    const timer = window.setTimeout(() => search(0), 350);
    return () => window.clearTimeout(timer);
  }, [search, hasKey]);

  async function openDetail(hit: CurseForgeHit) {
    setDetail(hit);
    setFiles(null);
    setFilesLoading(true);
    try {
      const list = await api.curseforgeFiles(
        hit.id,
        version || profile?.minecraftVersion || null,
        hit.projectType === "mod" ? loader || profile?.loader || null : null,
      );
      setFiles(list);
    } catch (err) {
      setError(String(err));
    } finally {
      setFilesLoading(false);
    }
  }

  async function install(hit: CurseForgeHit, file: CurseForgeFile) {
    if (!profile) {
      setError("Önce bir profil seçin.");
      return;
    }
    setBusy(file.id);
    setError(null);
    try {
      const outcome = await api.curseforgeInstall(profile.id, hit.id, file.id);
      setReport({
        title: `${hit.name} kuruldu`,
        message: outcome.message,
        warnings: outcome.warnings,
      });
      await onInstalled();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(null);
    }
  }

  async function saveKey() {
    const key = keyInput.trim();
    if (!key) {
      setKeyError("Önce anahtarı yapıştırın.");
      return;
    }
    setKeyBusy(true);
    setKeyError(null);
    try {
      await api.curseforgeSetKey(key);
      setKeyInput("");
      setHasKey(true);
      setShowKeyForm(false);
      setError(null);
    } catch (err) {
      setKeyError(String(err));
    } finally {
      setKeyBusy(false);
    }
  }

  const keyForm = (
    <form
      className="flex gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        void saveKey();
      }}
    >
      <input
        type="password"
        value={keyInput}
        onChange={(e) => setKeyInput(e.target.value)}
        placeholder="CurseForge API anahtarı"
        autoComplete="off"
        className="h-10 min-w-0 flex-1 rounded-lg border border-line-8 bg-ink-900 px-3 text-sm text-fg-90 outline-none transition placeholder:text-fg-25 focus:border-fade-400/60 focus:ring-2 focus:ring-fade-500/20"
      />
      <Button type="submit" variant="primary" disabled={keyBusy}>
        {keyBusy ? "Kaydediliyor…" : "Kaydet"}
      </Button>
    </form>
  );

  if (hasKey === null) {
    return (
      <div className="grid gap-4 md:grid-cols-2 2xl:grid-cols-3">
        {[0, 1, 2, 3, 4, 5].map((index) => (
          <div key={index} className="h-36 animate-pulse rounded-2xl bg-bg-5" />
        ))}
      </div>
    );
  }

  if (hasKey === false) {
    return (
      <div className="rounded-2xl border border-warn-line bg-warn-bg p-5">
        <p className="flex items-center gap-2 text-sm font-medium text-warn">
          <IconAlert className="h-4 w-4" /> CurseForge API anahtarı gerekli
        </p>
        <p className="mt-2 text-xs leading-relaxed text-warn/70">
          CurseForge araması resmi API anahtarı ister. Anahtarı console.curseforge.com
          adresinden alın ve buraya yapıştırın. Anahtar yerelde şifreli saklanır.
        </p>
        <div className="mt-4">{keyForm}</div>
        {keyError && <p className="mt-2 text-[11px] text-danger">{keyError}</p>}
      </div>
    );
  }

  return (
    <div>
      <form
        className="mb-4 flex gap-2"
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
            placeholder="CurseForge'da ara: jei, create, sodium…"
            className="h-10 w-full rounded-lg border border-line-8 bg-ink-900 pl-9 pr-3 text-sm text-fg-90 outline-none transition placeholder:text-fg-25 focus:border-fade-400/60 focus:ring-2 focus:ring-fade-500/20"
          />
        </div>
        <Button type="submit" variant="primary" disabled={loading}>
          Ara
        </Button>
        <Button
          type="button"
          variant="ghost"
          onClick={() => setShowKeyForm((value) => !value)}
        >
          {showKeyForm ? "Anahtarı kapat" : "Anahtarı değiştir"}
        </Button>
      </form>

      {showKeyForm && (
        <div className="mb-4 rounded-xl border border-line-8 bg-bg-2 p-3">
          {keyForm}
          {keyError && <p className="mt-2 text-[11px] text-danger">{keyError}</p>}
        </div>
      )}

      {error && (
        <div className="mb-4 flex items-start gap-3 rounded-xl border border-danger-line bg-danger-bg px-4 py-3">
          <IconAlert className="mt-0.5 h-4 w-4 shrink-0 text-danger" />
          <p className="flex-1 text-[11px] text-danger">{error}</p>
          <CopyButton text={error} />
        </div>
      )}

      {loading && (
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
            {result.total} sonuç
          </p>
          <div className="grid gap-4 md:grid-cols-2 2xl:grid-cols-3">
            {result.hits.map((hit) => (
              <article
                key={hit.id}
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
                      {initials(hit.name)}
                    </div>
                  )}
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-sm font-medium text-fg-strong" title={hit.name}>
                      {hit.name}
                    </p>
                    <p className="mt-0.5 truncate text-[11px] text-fg-35">
                      {hit.author || "Bilinmeyen yazar"}
                    </p>
                    <p className="mt-1 flex items-center gap-1 text-[11px] text-fg-30">
                      <IconDownload className="h-3 w-3" />
                      {formatCount(hit.downloads)}
                    </p>
                  </div>
                </div>

                <p className="mt-3 line-clamp-2 min-h-[2.5rem] text-xs leading-relaxed text-fg-40">
                  {hit.summary}
                </p>

                <div className="mt-4 border-t border-line-5 pt-3">
                  <Button
                    size="sm"
                    variant="subtle"
                    className="w-full"
                    onClick={() => openDetail(hit)}
                  >
                    Dosyalar
                  </Button>
                </div>
              </article>
            ))}
          </div>

          <div className="mt-5 flex items-center justify-between text-xs text-fg-35">
            <span>
              {result.offset + 1}–{Math.min(result.offset + 24, result.total)} /{" "}
              {formatCount(result.total)}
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
                disabled={result.offset + 24 >= result.total || loading}
                onClick={() => search(result.offset + 24)}
              >
                Sonraki
              </Button>
            </div>
          </div>
        </>
      )}

      <Modal
        open={detail !== null}
        title={detail?.name ?? ""}
        description={detail?.summary}
        onClose={() => setDetail(null)}
        width="max-w-2xl"
        footer={
          <Button variant="ghost" onClick={() => setDetail(null)}>
            Kapat
          </Button>
        }
      >
        {detail && (
          <div className="space-y-3">
            <div className="flex items-center gap-2 text-[11px] text-fg-40">
              <Badge>CurseForge</Badge>
              <span>{formatCount(detail.downloads)} indirme</span>
              <span>·</span>
              <span>{detail.author || "bilinmeyen yazar"}</span>
            </div>

            {detail.projectType === "modpack" && (
              <p className="rounded-lg border border-warn-line bg-warn-bg px-3 py-2 text-[11px] text-warn">
                CurseForge modpack kurulumu bu sürümde desteklenmiyor. Modpack
                için Modrinth sekmesini kullanın.
              </p>
            )}

            {files?.some((file) => !file.downloadUrl) && (
              <div className="rounded-lg border border-warn-line bg-warn-bg px-3 py-2 text-[11px] leading-relaxed text-warn">
                <p>
                  “İndirilemez” yazan dosyalar için yazar CurseForge'da üçüncü
                  taraf indirmeye izin vermemiş. Bu dosyalar API üzerinden
                  indirilemez.
                </p>
                {detail.websiteUrl && (
                  <button
                    type="button"
                    onClick={() => {
                      const url = detail.websiteUrl;
                      if (url) {
                        void api
                          .openUrl(url)
                          .catch((err) => setError(String(err)));
                      }
                    }}
                    className="mt-1.5 rounded-md border border-warn-line bg-bg-2 px-2 py-1 text-[11px] text-fg-80 transition hover:text-fg-strong"
                  >
                    CurseForge sayfasında aç
                  </button>
                )}
                <p className="mt-1.5 text-warn/70">
                  Dosyayı siteden indirip profildeki ilgili klasöre koyun
                  (mods, resourcepacks veya shaderpacks).
                </p>
              </div>
            )}

            {filesLoading ? (
              <p className="text-[11px] text-fg-30">Dosyalar yükleniyor…</p>
            ) : !files || files.length === 0 ? (
              <p className="text-[11px] text-warn">
                Seçili Minecraft sürümü ve yükleyici için dosya yok.
              </p>
            ) : (
              <ul className="max-h-72 space-y-2 overflow-y-auto pr-1">
                {files.map((file) => (
                  <li
                    key={file.id}
                    className="flex items-center gap-3 rounded-lg border border-line-5 bg-bg-2 px-3 py-2"
                  >
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-xs text-fg-80">{file.name}</p>
                      <p className="truncate text-[10px] text-fg-30">
                        {file.releaseType} · {file.fileName} · {formatBytes(file.size)}
                        {file.requiredDependencies > 0
                          ? ` · ${file.requiredDependencies} bağımlılık`
                          : ""}
                      </p>
                    </div>
                    <Button
                      size="sm"
                      variant="primary"
                      disabled={
                        busy === file.id ||
                        !profile ||
                        !file.downloadUrl ||
                        detail.projectType === "modpack"
                      }
                      title={
                        !file.downloadUrl && detail.projectType !== "modpack"
                          ? "Yazar üçüncü taraf indirmeye izin vermemiş"
                          : undefined
                      }
                      onClick={() => install(detail, file)}
                    >
                      {busy === file.id
                        ? "Kuruluyor…"
                        : detail.projectType === "modpack"
                          ? "Desteklenmiyor"
                          : file.downloadUrl
                            ? "Kur"
                            : "İndirilemez"}
                    </Button>
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}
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
          </div>
        )}
      </Modal>
    </div>
  );
}
