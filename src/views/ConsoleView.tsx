import { useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Badge } from "../components/ui/Badge";
import { Button } from "../components/ui/Button";
import { Card, SectionTitle } from "../components/ui/Card";
import { EmptyState } from "../components/ui/EmptyState";
import { Select } from "../components/ui/Field";
import { Modal } from "../components/ui/Modal";
import {
  IconAlert,
  IconDownload,
  IconPlay,
  IconSearch,
  IconTrash,
  IconChevronRight,
} from "../components/icons";
import { PageShell } from "../components/PageShell";
import { api, isTauri } from "../lib/api";
import { formatBytes, formatDuration } from "../lib/format";
import type {
  CrashReport,
  GameExit,
  GameLogLine,
  InstanceSummary,
  LauncherSettings,
} from "../types";

const LEVELS = [
  { value: "all", label: "Tümü" },
  { value: "error", label: "Hatalar" },
  { value: "warn", label: "Uyarılar" },
];

export function ConsoleView({
  instances,
  settings,
}: {
  instances: InstanceSummary[];
  settings: LauncherSettings | null;
}) {
  const [instanceId, setInstanceId] = useState(
    settings?.activeInstance ?? instances[0]?.id ?? "",
  );
  const [lines, setLines] = useState<GameLogLine[]>([]);
  const [running, setRunning] = useState<{ pid: number; startedAt: string } | null>(null);
  const [exit, setExit] = useState<GameExit | null>(null);
  const [crashes, setCrashes] = useState<CrashReport[]>([]);
  const [filter, setFilter] = useState("");
  const [level, setLevel] = useState("all");
  const [autoScroll, setAutoScroll] = useState(false);
  const [atBottom, setAtBottom] = useState(false);
  const [unread, setUnread] = useState(0);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [crashText, setCrashText] = useState<{ name: string; text: string } | null>(null);
  const [crashOpen, setCrashOpen] = useState(false);
  const logRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!instanceId && instances.length > 0) {
      setInstanceId(settings?.activeInstance ?? instances[0].id);
    }
  }, [instances, instanceId, settings]);

  // Profil degisince kaydirma sifirlanir; alta atilmaz.
  const linesEpochRef = useRef(0);
  const previousLineCountRef = useRef(0);
  useEffect(() => {
    linesEpochRef.current += 1;
    previousLineCountRef.current = 0;
    setAtBottom(false);
    setUnread(0);
    const el = logRef.current;
    if (el) el.scrollTop = 0;
  }, [instanceId]);

  async function loadFor(id: string) {
    if (!id || !isTauri()) return;
    try {
      const [log, state, lastExit, crashList] = await Promise.all([
        api.gameLog(id),
        api.gameState(id),
        api.gameExit(id),
        api.crashReports(id),
      ]);
      // Acilista yuklenen eski log "yeni satir" sayilmaz.
      previousLineCountRef.current = log.length;
      setLines(log);
      setRunning(state ? { pid: state.pid, startedAt: state.startedAt } : null);
      setExit(lastExit);
      setCrashes(crashList);
    } catch (err) {
      setError(String(err));
    }
  }

  useEffect(() => {
    loadFor(instanceId);
  }, [instanceId]);

  useEffect(() => {
    if (!isTauri()) return;

    let disposed = false;
    let unlistenLog: (() => void) | undefined;
    let unlistenExit: (() => void) | undefined;

    listen<GameLogLine>("game://log", (event) => {
      if (event.payload.instanceId !== instanceId) return;
      setLines((previous) => {
        const next = [...previous, event.payload];
        return next.length > 4000 ? next.slice(next.length - 4000) : next;
      });
    })
      .then((dispose) => {
        if (disposed) dispose();
        else unlistenLog = dispose;
      })
      .catch(() => undefined);

    listen<GameExit>("game://exit", async (event) => {
      if (event.payload.instanceId !== instanceId) return;
      setRunning(null);
      setExit(event.payload);
      const crashList = await api.crashReports(instanceId).catch(() => []);
      setCrashes(crashList);
    })
      .then((dispose) => {
        if (disposed) dispose();
        else unlistenExit = dispose;
      })
      .catch(() => undefined);

    return () => {
      disposed = true;
      unlistenLog?.();
      unlistenExit?.();
    };
  }, [instanceId]);

  // Kaydirma: otomatik kaydirma acik degilse hic kaydirma. Aciksa ve kullanici
  // zaten en alttaysa, yeni satirlar gorunur kalir. Acsa tamamen kaydirma.
  function scrollToBottom() {
    const el = logRef.current;
    if (!el) return;
    el.scrollTop = el.scrollHeight;
    setAtBottom(true);
    setUnread(0);
  }

  function onLogScroll() {
    const el = logRef.current;
    if (!el) return;
    const nearBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
    setAtBottom(nearBottom);
    if (nearBottom) setUnread(0);
  }

  // Yalnizca yeni gelen satirlar okunmamis sayilir; ayar veya kaydirma
  // degisikligi sayaci artirmaz.
  useEffect(() => {
    const previous = previousLineCountRef.current;
    previousLineCountRef.current = lines.length;
    if (lines.length <= previous) return;

    const added = lines.length - previous;
    const el = logRef.current;
    const nearBottom = el
      ? el.scrollHeight - el.scrollTop - el.clientHeight < 40
      : true;

    if (nearBottom && autoScroll) {
      scrollToBottom();
      return;
    }

    if (!nearBottom) {
      setAtBottom(false);
      setUnread((count) => count + added);
    }
    // autoScroll ve atBottom effecti tetikler; yeni satir kontrolu yukarida.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lines]);

  async function start() {
    setBusy(true);
    setError(null);
    setNotice(null);
    setExit(null);
    try {
      const result = await api.launchInstance(instanceId);
      setRunning({ pid: result.pid, startedAt: "0 sn" });
      setLines([]);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function stop() {
    setBusy(true);
    try {
      await api.gameStop(instanceId);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function saveLog() {
    setBusy(true);
    try {
      const path = await api.gameLogSave(instanceId);
      setNotice(`Log kaydedildi: ${path}`);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function openCrash(report: CrashReport) {
    try {
      const text = await api.crashRead(instanceId, report.name);
      setCrashText({ name: report.name, text });
      setCrashOpen(true);
    } catch (err) {
      setError(String(err));
    }
  }

  const visible = useMemo(() => {
    const needle = filter.trim().toLowerCase();
    return lines.filter((line) => {
      if (level !== "all" && line.level !== level) return false;
      if (!needle) return true;
      return line.line.toLowerCase().includes(needle);
    });
  }, [lines, filter, level]);

  const selected = instances.find((item) => item.id === instanceId) ?? null;
  const canStart = Boolean(instanceId) && Boolean(selected?.installed);
  const errorCount = lines.filter((line) => line.level === "error").length;
  const warnCount = lines.filter((line) => line.level === "warn").length;

  return (
    <PageShell
      title="Konsol"
      subtitle="Oyun log'unu canlı izleyin, arayın ve kaydedin."
      actions={
        <div className="flex gap-2">
          {running ? (
            <Button variant="danger" onClick={stop} disabled={busy}>
              Oyunu durdur
            </Button>
          ) : (
            <Button
              variant="primary"
              icon={<IconPlay className="h-4 w-4" />}
              onClick={start}
              disabled={busy || !canStart}
              title={
                selected && !selected.installed
                  ? "Profil kurulmadı. Once profili kurun."
                  : undefined
              }
            >
              Başlat
            </Button>
          )}
        </div>
      }
    >
      <div className="mb-4 flex flex-wrap items-center gap-2">
        <Select
          value={instanceId}
          onChange={(event) => setInstanceId(event.target.value)}
          className="!w-auto"
          aria-label="Profil"
        >
          {instances.map((item) => (
            <option key={item.id} value={item.id}>
              {item.name} · {item.minecraftVersion} · {item.loader}
            </option>
          ))}
        </Select>

        <div className="relative">
          <IconSearch className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-30" />
          <input
            value={filter}
            onChange={(event) => setFilter(event.target.value)}
            placeholder="Log ara…"
            className="h-9 w-56 rounded-lg border border-line-8 bg-ink-900 pl-9 pr-3 text-xs text-fg-85 outline-none focus:border-fade-400/60"
          />
        </div>

        <Select
          value={level}
          onChange={(event) => setLevel(event.target.value)}
          className="!w-auto !py-2 !text-xs"
          aria-label="Seviye"
        >
          {LEVELS.map((item) => (
            <option key={item.value} value={item.value}>
              {item.label}
            </option>
          ))}
        </Select>

        <label className="flex items-center gap-1.5 text-[11px] text-fg-40">
          <input
            type="checkbox"
            checked={autoScroll}
            onChange={(event) => setAutoScroll(event.target.checked)}
          />
          Otomatik kaydır
        </label>
        {!atBottom && (
          <button type="button" onClick={scrollToBottom} className="flex items-center gap-1 rounded-md border border-line-10 bg-bg-5 px-2 py-1 text-[11px] text-fg-70 hover:text-fg-strong">
            <IconChevronRight className="h-3 w-3 rotate-90" /> En Alta Git{unread > 0 ? ` (${unread} yeni)` : ""}
          </button>
        )}

        <div className="ml-auto flex gap-2">
          <Button size="sm" variant="ghost" onClick={() => setLines([])}>
            <IconTrash className="mr-1 h-3.5 w-3.5" /> Temizle
          </Button>
          <Button
            size="sm"
            variant="subtle"
            onClick={saveLog}
            disabled={busy || !instanceId}
          >
            <IconDownload className="mr-1 h-3.5 w-3.5" /> Log kaydet
          </Button>
        </div>
      </div>

      {notice && (
        <p className="mb-3 rounded-lg border border-cyan-glow/20 bg-cyan-glow/5 px-3 py-2 text-[11px] text-cyan-glow">
          {notice}
        </p>
      )}
      {error && (
        <p className="mb-3 rounded-lg border border-danger-line bg-danger-bg px-3 py-2 text-[11px] text-danger">
          {error}
        </p>
      )}

      {exit && (
        <div
          className={[
            "mb-3 flex flex-wrap items-center gap-3 rounded-xl border px-4 py-3 text-[11px]",
            exit.crashed
              ? "border-danger-line bg-danger-bg text-danger"
              : "border-cyan-glow/20 bg-cyan-glow/5 text-cyan-glow",
          ].join(" ")}
        >
          <Badge tone={exit.crashed ? "warn" : "ok"}>
            {exit.crashed ? "Oyun hata ile kapandı" : "Oyun normal kapandı"}
          </Badge>
          <span>Çıkış kodu: {exit.code ?? "bilinmiyor"}</span>
          <span>Süre: {formatDuration(exit.durationSecs)}</span>
          {exit.crashSummary && (
            <span className="truncate text-fg-50">Özet: {exit.crashSummary}</span>
          )}
          {exit.crashReport && (
            <span className="truncate text-fg-50">Crash: {exit.crashReport}</span>
          )}
        </div>
      )}

      <div className="grid flex-1 grid-cols-1 items-start gap-5 xl:grid-cols-[1.6fr_1fr]">
        <Card className="overflow-hidden p-0">
          <div className="flex items-center justify-between border-b border-line-5 px-4 py-2.5">
            <div className="flex items-center gap-2 text-[11px] text-fg-40">
              {running ? (
                <>
                  <span className="inline-block h-2 w-2 animate-pulse rounded-full bg-cyan-glow" />
                  Çalışıyor · PID {running.pid}
                </>
              ) : (
                "Oyun çalışmıyor"
              )}
            </div>
            <div className="flex gap-3 text-[11px]">
              <span className="text-danger">{errorCount} hata</span>
              <span className="text-warn">{warnCount} uyarı</span>
              <span className="text-fg-30">{lines.length} satır</span>
            </div>
          </div>

          <div ref={logRef} onScroll={onLogScroll} className="h-[520px] overflow-y-auto bg-ink-950/60 p-3 font-mono text-[11px] leading-relaxed">
            {visible.length === 0 ? (
              <div className="grid h-full place-items-center text-fg-25">
                <div className="text-center">
                  <p>Henüz log yok.</p>
                  <p className="mt-1 text-[10px]">
                    Oyunu başlatınca çıktı burada görünür.
                  </p>
                </div>
              </div>
            ) : (
              visible.map((line, index) => (
                <div
                  key={`${linesEpochRef.current}-${index}`}
                  className={[
                    "whitespace-pre-wrap break-words",
                    line.level === "error"
                      ? "text-danger"
                      : line.level === "warn"
                        ? "text-warn"
                        : line.stream === "stderr"
                          ? "text-fg-55"
                          : "text-fg-65",
                  ].join(" ")}
                >
                  {line.line}
                </div>
              ))
            )}
          </div>
        </Card>

        <div className="space-y-5">
          <Card className="p-5">
            <SectionTitle
              title="Crash raporları"
              hint="Profilin crash-reports klasörü."
              action={<Badge>{crashes.length}</Badge>}
            />
            {crashes.length === 0 ? (
              <EmptyState
                icon={<IconAlert className="h-6 w-6" />}
                title="Rapor yok"
                description="Oyun çökerse raporlar burada listelenir."
              />
            ) : (
              <ul className="divide-y divide-line-5">
                {crashes.slice(0, 8).map((report) => (
                  <li key={report.name} className="flex items-center gap-2 py-2">
                    <button
                      type="button"
                      onClick={() => openCrash(report)}
                      className="min-w-0 flex-1 truncate text-left text-[11px] text-fg-70 hover:text-fg-strong"
                    >
                      {report.name}
                    </button>
                    <span className="text-[10px] text-fg-25">
                      {formatBytes(report.size)}
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </Card>

          <Card className="flex items-start gap-3 p-4">
            <IconAlert className="mt-0.5 h-4 w-4 shrink-0 text-warn" />
            <p className="text-[11px] leading-relaxed text-fg-35">
              Log dosyaları otomatik olarak veri klasöründeki <span className="text-fg-60">logs/</span>{" "}
              altında tutulur. “Log kaydet” ayrıca Downloads klasörüne kopya yazar.
              Ayarlardan “oyun kapanınca konsolu göster” seçeneği yönetilir.
            </p>
          </Card>
        </div>
      </div>

      <Modal
        open={crashOpen}
        title={crashText?.name ?? "Crash raporu"}
        onClose={() => setCrashOpen(false)}
        width="max-w-3xl"
        footer={
          <Button variant="primary" onClick={() => setCrashOpen(false)}>
            Kapat
          </Button>
        }
      >
        <pre className="max-h-[420px] overflow-auto whitespace-pre-wrap rounded-lg bg-ink-900/70 p-3 font-mono text-[11px] text-fg-60">
          {crashText?.text}
        </pre>
      </Modal>
    </PageShell>
  );
}
