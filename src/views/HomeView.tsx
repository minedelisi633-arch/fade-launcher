import { Badge } from "../components/ui/Badge";
import { Button } from "../components/ui/Button";
import { Card, SectionTitle } from "../components/ui/Card";
import { EmptyState } from "../components/ui/EmptyState";
import { CopyButton } from "../components/CopyButton";
import { InstallBar } from "../components/InstallBar";
import {
  IconAlert,
  IconDownload,
  IconInbox,
  IconPlay,
  IconSparkles,
} from "../components/icons";
import { PageShell } from "../components/PageShell";
import {
  gradientFor,
  initials,
  isInstallActive,
  loaderLabel,
} from "../lib/format";
import type { PageId } from "../App";
import type {
  AccountSummary,
  AnnouncementFeed,
  InstanceSummary,
  InstallProgress,
  LauncherSettings,
} from "../types";

function formatAnnouncementDate(value: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return date.toLocaleString("tr-TR", {
    day: "2-digit",
    month: "long",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function HomeView({
  instances,
  settings,
  loading,
  jobs,
  accounts,
  launching,
  launchMessage,
  announcementFeed,
  announcementError,
  onNavigate,
  onInstall,
  onCancel,
  onPlay,
}: {
  instances: InstanceSummary[];
  settings: LauncherSettings | null;
  loading: boolean;
  jobs: Record<string, InstallProgress>;
  accounts: AccountSummary[];
  launching: string | null;
  launchMessage: string | null;
  announcementFeed: AnnouncementFeed | null;
  announcementError: string | null;
  onNavigate: (page: PageId) => void;
  onInstall: (id: string) => void;
  onCancel: (id: string) => void;
  onPlay: (id: string) => void;
}) {
  // Etkin profil silinmisse veya hic secilmemisse ilk profil gosterilir.
  const active =
    instances.find((instance) => instance.id === settings?.activeInstance) ??
    instances[0] ??
    null;
  const activeAccount =
    accounts.find((account) => account.isDefault) ?? accounts[0] ?? null;
  const recent = instances.slice(0, 3);
  const jobList = Object.values(jobs);
  const activeJob = active ? jobs[active.id] : undefined;

  return (
    <PageShell
      title="Ana Sayfa"
      subtitle="Profilinizi seçin ve oyuna hazır olun."
      actions={
        loading ? (
          <Badge>Yükleniyor…</Badge>
        ) : active?.installed ? (
          <Badge tone="ok">Oyuna hazır</Badge>
        ) : active ? (
          <Badge tone="warn">Kurulum gerekli</Badge>
        ) : (
          <Badge tone="accent">Başlangıç</Badge>
        )
      }
    >
      <div className="grid flex-1 grid-cols-1 items-start gap-6 xl:grid-cols-[1.5fr_1fr]">
        <div className="space-y-6">
          <Card className="relative overflow-hidden p-7">
            <div className="pointer-events-none absolute -right-20 -top-24 h-64 w-64 rounded-full bg-fade-500/20 blur-3xl" />
            <div className="pointer-events-none absolute -bottom-24 left-10 h-48 w-48 rounded-full bg-cyan-glow/10 blur-3xl" />

            {loading ? (
              <div className="h-44 animate-pulse rounded-xl bg-bg-5" />
            ) : active ? (
              <div className="relative">
                <div className="flex flex-col gap-6 sm:flex-row sm:items-center sm:justify-between">
                  <div className="flex items-center gap-5">
                    {active.iconUrl ? (
                      <img
                        src={active.iconUrl}
                        alt=""
                        className="h-20 w-20 shrink-0 rounded-2xl object-cover shadow-lg"
                        style={{ imageRendering: "pixelated" }}
                      />
                    ) : (
                      <div
                        className={`grid h-20 w-20 shrink-0 place-items-center rounded-2xl bg-gradient-to-br ${gradientFor(active.name)} text-[22px] text-white shadow-lg`}
                        aria-hidden="true"
                      >
                        {initials(active.name)}
                      </div>
                    )}
                    <div className="min-w-0">
                      <p className="text-[11px] uppercase tracking-[0.18em] text-fg-30">
                        Seçili profil
                      </p>
                      <h2 className="mt-1 truncate text-2xl font-semibold text-fg-strong">
                        {active.name}
                      </h2>
                      <div className="mt-2 flex flex-wrap items-center gap-2">
                        <Badge tone="accent">
                          Minecraft {active.minecraftVersion}
                        </Badge>
                        <Badge>{loaderLabel(active.loader)}</Badge>
                        <Badge tone={active.installed ? "ok" : "warn"}>
                          {active.installed ? "Kurulu" : "Kurulmadı"}
                        </Badge>
                      </div>
                    </div>
                  </div>

                  <div className="flex flex-col items-stretch gap-2 sm:items-end">
                    {active.installed ? (
                      <>
                        {accounts.length === 0 ? (
                          <>
                            <Button
                              size="lg"
                              variant="primary"
                              className="w-full px-8 sm:w-auto"
                              onClick={() => onNavigate("accounts")}
                            >
                              Hesap ekle
                            </Button>
                            <p className="text-[11px] text-fg-25">
                              Oynamak için önce bir hesap ekleyin.
                            </p>
                          </>
                        ) : (
                          <>
                            <Button
                              size="lg"
                              variant="primary"
                              icon={<IconPlay className="h-5 w-5" />}
                              disabled={launching === active.id}
                              className="w-full px-10 sm:w-auto"
                              onClick={() => onPlay(active.id)}
                            >
                              {launching === active.id ? "Başlatılıyor…" : "OYNA"}
                            </Button>
                            <p className="text-[11px] text-fg-25">
                              Hesap: {activeAccount?.name ?? "—"}
                            </p>
                          </>
                        )}
                      </>
                    ) : (
                      <>
                        <Button
                          size="lg"
                          variant="primary"
                          icon={<IconDownload className="h-5 w-5" />}
                          className="w-full px-8 sm:w-auto"
                          disabled={
                            isInstallActive(activeJob?.phase) ||
                            activeJob?.phase === "preparing"
                          }
                          onClick={() => onInstall(active.id)}
                        >
                          {activeJob?.phase === "error"
                            ? "Tekrar dene"
                            : "Profili kur"}
                        </Button>
                        <p className="text-[11px] text-fg-25">
                          Dosyalar resmi sunuculardan indirilecek.
                        </p>
                      </>
                    )}
                  </div>
                </div>

                {activeJob && (
                  <div className="mt-5">
                    <InstallBar
                      job={activeJob}
                      onCancel={() => onCancel(active.id)}
                    />
                  </div>
                )}

                {launchMessage && (
                  <div className="mt-4 flex items-start gap-2 rounded-lg border border-line-5 bg-bg-3 px-3 py-2">
                    <p className="flex-1 text-[11px] text-fg-50">{launchMessage}</p>
                    <CopyButton text={launchMessage} />
                  </div>
                )}
              </div>
            ) : (
              <div className="relative">
                <p className="text-[11px] uppercase tracking-[0.18em] text-fg-30">
                  Başlangıç
                </p>
                <h2 className="mt-2 text-2xl font-semibold text-fg-strong">
                  Henüz profil yok
                </h2>
                <p className="mt-2 max-w-md text-sm leading-relaxed text-fg-40">
                  İlk profilinizi oluşturun. Sürümü seçin; kurulum ve dosya indirme
                  launcher tarafından yapılır.
                </p>
                <Button
                  className="mt-5"
                  variant="primary"
                  onClick={() => onNavigate("profiles")}
                >
                  Profil oluştur
                </Button>
              </div>
            )}
          </Card>

          <Card className="p-6">
            <SectionTitle
              title="Son oynanan profiller"
              hint="En son kullanılan profiller üstte görünür."
              action={
                instances.length > 0 ? (
                  <Button size="sm" variant="ghost" onClick={() => onNavigate("profiles")}>
                    Tümü
                  </Button>
                ) : undefined
              }
            />
            {recent.length === 0 ? (
              <EmptyState
                icon={<IconInbox className="h-7 w-7" />}
                title="Liste boş"
                description="Profil oluşturduğunuzda burada görünecek."
              />
            ) : (
              <ul className="divide-y divide-line-5">
                {recent.map((instance) => {
                  const isActive = instance.id === settings?.activeInstance;
                  return (
                    <li
                      key={instance.id}
                      className="flex items-center gap-3 py-3 first:pt-0 last:pb-0"
                    >
                      {instance.iconUrl ? (
                        <img
                          src={instance.iconUrl}
                          alt=""
                          className="h-9 w-9 shrink-0 rounded-lg object-cover"
                          style={{ imageRendering: "pixelated" }}
                        />
                      ) : (
                        <div
                          className={`grid h-9 w-9 shrink-0 place-items-center rounded-lg bg-gradient-to-br ${gradientFor(instance.name)} text-xs font-bold text-white`}
                        >
                          {initials(instance.name)}
                        </div>
                      )}
                      <div className="min-w-0 flex-1">
                        <p className="truncate text-sm text-fg-85">
                          {instance.name}
                        </p>
                        <p className="text-[11px] text-fg-30">
                          {instance.minecraftVersion} · {loaderLabel(instance.loader)}
                        </p>
                      </div>
                      {isActive ? (
                        <Badge tone="ok">Etkin</Badge>
                      ) : (
                        <Badge tone={instance.installed ? "default" : "warn"}>
                          {instance.installed ? "Kurulu" : "Kurulmadı"}
                        </Badge>
                      )}
                    </li>
                  );
                })}
              </ul>
            )}
          </Card>
        </div>

        <div className="space-y-6">
          <Card className="p-6">
            <SectionTitle
              title="İndirmeler"
              hint="Kurulum ve indirme durumları."
            />
            {jobList.length === 0 ? (
              <EmptyState
                icon={<IconDownload className="h-7 w-7" />}
                title="İndirme yok"
                description="Profil kurduğunuzda ilerleme burada görünecek."
              />
            ) : (
              <ul className="space-y-3">
                {jobList.map((job) => {
                  const instance = instances.find(
                    (item) => item.id === job.profileId,
                  );
                  return (
                    <li key={job.profileId}>
                      <p className="mb-1.5 truncate text-[11px] text-fg-45">
                        {instance?.name ?? job.profileId}
                      </p>
                      <InstallBar
                        job={job}
                        onCancel={() => onCancel(job.profileId)}
                      />
                    </li>
                  );
                })}
              </ul>
            )}
          </Card>

          <Card className="p-6">
            <SectionTitle title="Haberler ve duyurular" />
            {announcementError ? (
              <EmptyState
                icon={<IconAlert className="h-7 w-7" />}
                title="Duyurular yüklenemedi"
                description={announcementError}
              />
            ) : !announcementFeed ? (
              <div className="h-24 animate-pulse rounded-xl bg-bg-5" />
            ) : !announcementFeed.configured ? (
              <EmptyState
                icon={<IconSparkles className="h-7 w-7" />}
                title="Duyuru servisi bağlı değil"
                description="Admin hesabıyla Duyurular sayfasından servis ayarlanıp duyuru yayınlandığında burada görünecek."
              />
            ) : announcementFeed.announcements.length === 0 ? (
              <EmptyState
                icon={<IconSparkles className="h-7 w-7" />}
                title="Henüz duyuru yok"
                description="Admin hesabı duyuru yayınladığında burada görünecek."
              />
            ) : (
              <ul className="max-h-80 space-y-4 overflow-y-auto pr-1">
                {announcementFeed.announcements.map((announcement) => (
                  <li
                    key={announcement.id}
                    className="rounded-xl border border-line-5 bg-bg-2 p-4"
                  >
                    <div className="flex items-start justify-between gap-3">
                      <p className="text-sm font-medium text-fg-strong">
                        {announcement.title}
                      </p>
                    </div>
                    <p className="mt-1 text-[11px] text-fg-30">
                      {formatAnnouncementDate(announcement.createdAt)}
                    </p>
                    <p className="mt-2 whitespace-pre-line text-xs leading-relaxed text-fg-50">
                      {announcement.body}
                    </p>
                  </li>
                ))}
              </ul>
            )}
          </Card>

          <Card className="flex items-start gap-3 p-4">
            <IconAlert className="mt-0.5 h-4 w-4 shrink-0 text-warn" />
            <p className="text-[11px] leading-relaxed text-fg-35">
              Kurulum tamamlanınca dosyalar doğrulanır. Yarım kalan indirmeler bir
              sonraki denemede yeniden indirilir.
            </p>
          </Card>
        </div>
      </div>
    </PageShell>
  );
}
