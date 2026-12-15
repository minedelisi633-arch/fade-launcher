import { Button } from "./ui/Button";
import { formatBytes, formatDuration, isInstallActive } from "../lib/format";
import type { InstallProgress } from "../types";

const PHASE_LABEL: Record<string, string> = {
  preparing: "Hazırlanıyor",
  checking: "Dosyalar kontrol ediliyor",
  downloading: "İndiriliyor",
  finalizing: "Kuruluyor",
  done: "Kuruldu",
  error: "Hata",
  cancelled: "İptal edildi",
};

export function InstallBar({
  job,
  onCancel,
}: {
  job: InstallProgress;
  onCancel?: () => void;
}) {
  const active = isInstallActive(job.phase);
  const percent = Math.max(0, Math.min(100, job.percent));

  return (
    <div className="rounded-xl border border-line-5 bg-ink-900/70 p-3">
      <div className="flex items-center justify-between gap-3 text-[11px]">
        <span className={job.phase === "error" ? "text-danger" : "text-fg-60"}>
          {PHASE_LABEL[job.phase] ?? job.phase}
          {job.phase === "downloading" && job.message ? ` · ${job.message}` : ""}
        </span>
        <span className="font-mono text-fg-50">{percent.toFixed(0)}%</span>
      </div>

      <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-bg-5">
        <div
          className={[
            "h-full rounded-full transition-[width] duration-200",
            job.phase === "error" ? "bg-danger-solid" : "bg-gradient-to-r from-fade-500 to-cyan-glow",
          ].join(" ")}
          style={{ width: `${active || job.phase === "done" ? percent : 0}%` }}
        />
      </div>

      <div className="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-[11px] text-fg-35">
        {job.total > 0 && (
          <span>
            {formatBytes(job.downloaded)} / {formatBytes(job.total)}
          </span>
        )}
        {job.filesTotal > 0 && (
          <span>
            {job.filesChecked} / {job.filesTotal} dosya
          </span>
        )}
        {job.speed > 0 && <span>{formatBytes(job.speed)}/sn</span>}
        {job.etaSeconds !== null && job.etaSeconds > 0 && (
          <span>~{formatDuration(job.etaSeconds)}</span>
        )}
      </div>

      {job.phase === "error" && (
        <p className="mt-2 text-[11px] leading-relaxed text-danger">{job.message}</p>
      )}
      {job.phase === "cancelled" && (
        <p className="mt-2 text-[11px] text-warn">{job.message}</p>
      )}

      {active && onCancel && (
        <div className="mt-2">
          <Button size="sm" variant="ghost" onClick={onCancel}>
            İptal et
          </Button>
        </div>
      )}
    </div>
  );
}
