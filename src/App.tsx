import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Sidebar } from "./components/Sidebar";
import { AccountsView } from "./views/AccountsView";
import { AnnouncementsView } from "./views/AnnouncementsView";
import { ConsoleView } from "./views/ConsoleView";
import { HomeView } from "./views/HomeView";
import { ModsView } from "./views/ModsView";
import { ProfilesView } from "./views/ProfilesView";
import { SettingsView } from "./views/SettingsView";
import { api, isTauri } from "./lib/api";
import { isInstallActive } from "./lib/format";
import type {
  AccountSummary,
  AnnouncementFeed,
  GameExit,
  InstanceSummary,
  InstallProgress,
  LauncherSettings,
} from "./types";

export type PageId =
  | "home"
  | "profiles"
  | "mods"
  | "accounts"
  | "announcements"
  | "console"
  | "settings";

function errorJob(profileId: string, message: string): InstallProgress {
  return {
    profileId,
    phase: "error",
    percent: 0,
    downloaded: 0,
    total: 0,
    speed: 0,
    etaSeconds: null,
    filesChecked: 0,
    filesTotal: 0,
    message,
  };
}

export default function App() {
  const [page, setPage] = useState<PageId>("home");
  const [instances, setInstances] = useState<InstanceSummary[]>([]);
  const [accounts, setAccounts] = useState<AccountSummary[]>([]);
  const [settings, setSettings] = useState<LauncherSettings | null>(null);
  const [launching, setLaunching] = useState<string | null>(null);
  const [launchMessage, setLaunchMessage] = useState<string | null>(null);
  const [jobs, setJobs] = useState<Record<string, InstallProgress>>({});
  const [version, setVersion] = useState("0.2.1");
  const [loading, setLoading] = useState(true);
  const [backendError, setBackendError] = useState<string | null>(null);
  const [announcementFeed, setAnnouncementFeed] = useState<AnnouncementFeed | null>(null);
  const [announcementError, setAnnouncementError] = useState<string | null>(null);
  // Iptal edilen profiller: iptal sonrasi gelen gecikmis ilerleme olaylari yok sayilir.
  const stoppedRef = useRef<Set<string>>(new Set());

  const reload = useCallback(async () => {
    if (!isTauri()) {
      setLoading(false);
      setBackendError("Arayüz önizlemesi: Rust backend bağlı değil.");
      return;
    }

    try {
      // Tek bir cagri hata verse bile diger veriler yuklenmeye devam eder.
      const [list, loadedSettings, loadedAccounts, loadedAnnouncements] =
        await Promise.allSettled([
          api.listInstances(),
          api.settingsGet(),
          api.listAccounts(),
          api.announcementsList(),
        ]);
      if (list.status === "fulfilled") setInstances(list.value);
      if (loadedSettings.status === "fulfilled") setSettings(loadedSettings.value);
      if (loadedAccounts.status === "fulfilled") setAccounts(loadedAccounts.value);
      // Duyuru hatasi genel backend hatasi sayilmaz; kart kendi mesajini gosterir.
      if (loadedAnnouncements.status === "fulfilled") {
        setAnnouncementFeed(loadedAnnouncements.value);
        setAnnouncementError(null);
      } else {
        setAnnouncementError(String(loadedAnnouncements.reason));
      }

      const failed = [list, loadedSettings, loadedAccounts].find(
        (result) => result.status === "rejected",
      );
      setBackendError(
        failed && failed.status === "rejected" ? String(failed.reason) : null,
      );
    } catch (error) {
      setBackendError(String(error));
    } finally {
      setLoading(false);
    }
  }, []);

  // Tema secimi kok elemana yazilir; renkler CSS degiskenlerinden gelir.
  useEffect(() => {
    const theme = settings?.theme || "minecraft";
    document.documentElement.dataset.theme = theme;
    try { localStorage.setItem("fade-theme", theme); } catch { /* yoksay */ }
  }, [settings?.theme]);

  useEffect(() => {
    reload();
    if (isTauri()) {
      api
        .appInfo()
        .then((info) => setVersion(info.version))
        .catch(() => undefined);
    }
  }, [reload]);

  // Oyun kapaninca profil listesi yenilenir; ayar aciksa konsol acilir.
  useEffect(() => {
    if (!isTauri()) return;

    let disposed = false;
    let unlisten: (() => void) | undefined;

    listen<GameExit>("game://exit", (event) => {
      reload();
      if (settings?.showConsoleOnExit) {
        setPage("console");
      }
      if (event.payload.crashed) {
        setLaunchMessage(
          `Oyun hata ile kapandı (kod ${event.payload.code ?? "?"}). Konsolda ayrıntı var.`,
        );
      }
    })
      .then((dispose) => {
        if (disposed) dispose();
        else unlisten = dispose;
      })
      .catch(() => undefined);

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [reload, settings?.showConsoleOnExit]);

  // Kurulum ilerlemesi Rust tarafindan olay olarak gelir.
  useEffect(() => {
    if (!isTauri()) return;

    let cancelled = false;
    let unlisten: (() => void) | undefined;

    listen<InstallProgress>("install://progress", (event) => {
      const job = event.payload;
      if (isInstallActive(job.phase) && stoppedRef.current.has(job.profileId)) {
        return;
      }
      setJobs((previous) => ({ ...previous, [job.profileId]: job }));
      if (job.phase === "done" || job.phase === "error") {
        reload();
      }
    })
      .then((dispose) => {
        if (cancelled) dispose();
        else unlisten = dispose;
      })
      .catch((error) => setBackendError(String(error)));

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [reload]);

  const installProfile = useCallback(async (id: string) => {
    stoppedRef.current.delete(id);
    setJobs((previous) => ({
      ...previous,
      [id]: {
        profileId: id,
        phase: "preparing",
        percent: 0,
        downloaded: 0,
        total: 0,
        speed: 0,
        etaSeconds: null,
        filesChecked: 0,
        filesTotal: 0,
        message: "Başlatılıyor",
      },
    }));

    try {
      await api.installInstance(id);
    } catch (error) {
      setJobs((previous) => ({ ...previous, [id]: errorJob(id, String(error)) }));
    }
  }, []);

  const cancelInstall = useCallback(async (id: string) => {
    try {
      const cancelled = await api.cancelInstall(id);
      setJobs((previous) => {
        const job = previous[id];
        if (!job) return previous;

        // Iptal onaylandi: arayuzu hemen guncelle.
        if (cancelled) {
          stoppedRef.current.add(id);
          return {
            ...previous,
            [id]: {
              ...job,
              phase: "cancelled",
              speed: 0,
              etaSeconds: null,
              message: "Kurulum iptal edildi",
            },
          };
        }

        // Arka planda calisan gorev yok: eski durumu temizle.
        stoppedRef.current.add(id);
        const next = { ...previous };
        delete next[id];
        return next;
      });
    } catch (error) {
      setJobs((previous) => ({ ...previous, [id]: errorJob(id, String(error)) }));
    }
  }, []);

  const launchProfile = useCallback(
    async (id: string) => {
      setLaunching(id);
      setLaunchMessage(null);
      try {
        const result = await api.launchInstance(id);
        setLaunchMessage(
          `${result.instance} başlatıldı · ${result.account} · PID ${result.pid}`,
        );
        await reload();
      } catch (error) {
        setLaunchMessage(String(error));
      } finally {
        setLaunching(null);
      }
    },
    [reload],
  );

  const activeAccount =
    accounts.find((account) => account.isDefault) ?? accounts[0] ?? null;
  const isAdmin = accounts.some((account) => account.isAdmin);

  // Admin hesabi kaldirilirsa Duyurular sayfasindan cikilir.
  useEffect(() => {
    if (page === "announcements" && !loading && !isAdmin) {
      setPage("home");
    }
  }, [page, loading, isAdmin]);

  return (
    <div className="flex h-full bg-ink-900">
      <Sidebar
        page={page}
        onNavigate={setPage}
        version={version}
        activeAccount={activeAccount}
        isAdmin={isAdmin}
      />

      <main className="relative flex-1 overflow-hidden bg-gradient-to-b from-ink-850 via-ink-900 to-ink-950">
        <div className="pointer-events-none absolute -top-40 left-1/3 h-96 w-96 rounded-full bg-fade-500/10 blur-[120px]" />
        <div className="pointer-events-none absolute bottom-0 right-10 h-72 w-72 rounded-full bg-cyan-glow/8 blur-[120px]" />

        <div className="relative flex h-full flex-col">
          {backendError && (
            <div className="border-b border-warn-line bg-warn-bg px-8 py-2 text-xs text-warn">
              {backendError}
            </div>
          )}

          {page === "home" && (
            <HomeView
              instances={instances}
              settings={settings}
              loading={loading}
              jobs={jobs}
              accounts={accounts}
              launching={launching}
              launchMessage={launchMessage}
              announcementFeed={announcementFeed}
              announcementError={announcementError}
              onNavigate={setPage}
              onInstall={installProfile}
              onCancel={cancelInstall}
              onPlay={launchProfile}
            />
          )}
          {page === "profiles" && (
            <ProfilesView
              instances={instances}
              settings={settings}
              accounts={accounts}
              loading={loading}
              jobs={jobs}
              launching={launching}
              onReload={reload}
              onInstall={installProfile}
              onCancel={cancelInstall}
              onPlay={launchProfile}
            />
          )}
          {page === "mods" && (
            <ModsView instances={instances} settings={settings} onReload={reload} />
          )}
          {page === "announcements" && isAdmin && (
            <AnnouncementsView
              feed={announcementFeed}
              feedError={announcementError}
              onReload={reload}
            />
          )}
          {page === "console" && (
            <ConsoleView instances={instances} settings={settings} />
          )}
          {page === "accounts" && (
            <AccountsView
              accounts={accounts}
              clientId={settings?.microsoftClientId ?? ""}
              onReload={reload}
            />
          )}
          {page === "settings" && (
            <SettingsView settings={settings} onReload={reload} />
          )}
        </div>
      </main>
    </div>
  );
}
