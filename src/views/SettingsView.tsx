import { useEffect, useRef, useState } from "react";
import { Badge } from "../components/ui/Badge";
import { Button } from "../components/ui/Button";
import { Card, SectionTitle } from "../components/ui/Card";
import { Field, Input } from "../components/ui/Field";
import { IconCheck, IconCpu, IconFolder } from "../components/icons";
import { PageShell } from "../components/PageShell";
import { api, isTauri } from "../lib/api";
import type { HealthReport, LauncherSettings, MemoryInfo } from "../types";

const RAM_STEP = 512;
const RAM_MIN = 512;
const RAM_MAX = 32768;

const THEMES = [
  {
    id: "minecraft",
    label: "Minecraft",
    hint: "Ana tema · çim ve toprak",
    swatch: "from-[#292017] to-[#5da032]",
  },
  {
    id: "midnight",
    label: "Gece",
    hint: "Koyu mavi",
    swatch: "from-[#0a0d16] to-[#6d5bf5]",
  },
  {
    id: "violet",
    label: "Mor",
    hint: "Koyu mor ve pembe",
    swatch: "from-[#150a2b] to-[#9b4dff]",
  },
  {
    id: "emerald",
    label: "Zümrüt",
    hint: "Koyu yeşil",
    swatch: "from-[#061611] to-[#16b97a]",
  },
  {
    id: "daylight",
    label: "Gündüz",
    hint: "Açık tema",
    swatch: "from-[#f1f4fa] to-[#4634b8]",
  },
];

export function SettingsView({
  settings,
  onReload,
}: {
  settings: LauncherSettings | null;
  onReload: () => Promise<void>;
}) {
  const [form, setForm] = useState<LauncherSettings | null>(settings);
  const [health, setHealth] = useState<HealthReport | null>(null);
  const [memory, setMemory] = useState<MemoryInfo | null>(null);
  const [status, setStatus] = useState<"idle" | "saving" | "saved" | "error">("idle");
  const [error, setError] = useState<string | null>(null);

  // Tema kaydi gibi disaridan gelen yenileme bekleyen duzenlemeleri ezmesin:
  // form yalnizca yeni gelen ayarlar gercekten farkliysa (ve dirty degilse) guncellenir.
  const lastSettingsRef = useRef<LauncherSettings | null>(null);
  useEffect(() => {
    if (!settings) return;
    if (lastSettingsRef.current === null) {
      lastSettingsRef.current = settings;
      setForm(settings);
      return;
    }
    if (JSON.stringify(lastSettingsRef.current) === JSON.stringify(settings)) return;
    lastSettingsRef.current = settings;
    setForm((current) =>
      current && JSON.stringify(current) !== JSON.stringify(lastSettingsRef.current)
        ? { ...settings, ...current, theme: settings.theme }
        : settings,
    );
  }, [settings]);

  useEffect(() => {
    if (!isTauri()) return;
    api
      .healthReport()
      .then(setHealth)
      .catch(() => undefined);
    api
      .systemMemory()
      .then(setMemory)
      .catch(() => undefined);
  }, []);

  const dirty =
    form !== null && settings !== null && JSON.stringify(form) !== JSON.stringify(settings);

  // Ayarlar sayfasi her acildiginda secili temayi geri yukler.
  useEffect(() => {
    const theme = document.documentElement.dataset.theme || form?.theme || settings?.theme || "minecraft";
    document.documentElement.dataset.theme = theme;
    try { localStorage.setItem("fade-theme", theme); } catch { /* yoksay */ }
  }, []);

  async function save() {
    if (!form) return;
    setStatus("saving");
    setError(null);
    try {
      await api.settingsSave(form);
      await onReload();
      setStatus("saved");
      window.setTimeout(() => setStatus("idle"), 2500);
    } catch (err) {
      setError(String(err));
      setStatus("error");
    }
  }

  function resetDownloadDir() {
    if (!form || !health) return;
    setForm({ ...form, downloadDir: health.paths.downloads });
  }

  function exportSettings() {
    if (!form) return;
    const blob = new Blob([JSON.stringify(form, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = "fade-launcher-settings.json";
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
    URL.revokeObjectURL(url);
  }

  function importSettings(file: File) {
    const reader = new FileReader();
    reader.onload = () => {
      try {
        const parsed = JSON.parse(String(reader.result)) as Partial<LauncherSettings>;
        setForm((current) => (current ? { ...current, ...parsed } : current));
      } catch {
        setError("Ayarlar dosyası okunamadı.");
        setStatus("error");
      }
    };
    reader.readAsText(file);
  }

  if (!form) {
    return (
      <PageShell title="Ayarlar" subtitle="Launcher ayarlarını yönetin.">
        <div className="h-64 animate-pulse rounded-2xl bg-bg-5" />
      </PageShell>
    );
  }

  return (
    <PageShell
      title="Ayarlar"
      subtitle="Bu ayarlar yerel veritabanına kaydedilir."
      actions={
        <div className="flex items-center gap-3">
          {status === "saved" && (
            <span className="flex items-center gap-1 text-xs text-cyan-glow">
              <IconCheck className="h-3.5 w-3.5" /> Kaydedildi
            </span>
          )}
          <Button variant="primary" onClick={save} disabled={!dirty || status === "saving"}>
            {status === "saving" ? "Kaydediliyor…" : "Kaydet"}
          </Button>
        </div>
      }
    >
      <div className="grid flex-1 grid-cols-1 items-start gap-6 xl:grid-cols-2">
        <div className="space-y-6">
          <Card className="p-6">
            <SectionTitle
              title="Bellek"
              hint="Oyun JVM'ine verilecek RAM miktarı."
              action={<IconCpu className="h-4 w-4 text-fg-25" />}
            />

            {memory && (
              <p className="mb-4 rounded-lg border border-line-5 bg-bg-2 px-3 py-2 text-[11px] text-fg-35">
                Sistem: {memory.totalMb} MB toplam · {memory.availableMb} MB
                kullanılabilir (%{memory.usedPercent} dolu).
                {form.memoryMaxMb > Math.max(1024, memory.availableMb - 1024) && (
                  <span className="mt-1 block text-warn">
                    Seçilen maksimum RAM kullanılabilir belleğe çok yakın.
                  </span>
                )}
              </p>
            )}

            <div className="space-y-5">
              <div>
                <div className="flex items-center justify-between text-xs">
                  <span className="text-fg-55">Maksimum RAM</span>
                  <span className="font-mono text-fg-80">{form.memoryMaxMb} MB</span>
                </div>
                <input
                  type="range"
                  min={RAM_MIN}
                  max={RAM_MAX}
                  step={RAM_STEP}
                  value={form.memoryMaxMb}
                  onChange={(event) =>
                    setForm({
                      ...form,
                      memoryMaxMb: Number(event.target.value),
                      memoryMinMb: Math.min(form.memoryMinMb, Number(event.target.value)),
                    })
                  }
                  className="mt-2 w-full"
                />
              </div>

              <div>
                <div className="flex items-center justify-between text-xs">
                  <span className="text-fg-55">Minimum RAM</span>
                  <span className="font-mono text-fg-80">{form.memoryMinMb} MB</span>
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
          </Card>

          <Card className="p-6">
            <SectionTitle title="Java" hint="Boş bırakılırsa sistemdeki java kullanılır." />
            <Field label="Java yolu (java.exe)">
              <Input
                value={form.javaPath}
                placeholder="C:\\Program Files\\Java\\jdk-21\\bin\\java.exe"
                onChange={(event) => setForm({ ...form, javaPath: event.target.value })}
              />
            </Field>
            <p className="mt-2 text-[11px] text-fg-25">
              Boş bırakılırsa profile uygun Java otomatik seçilir; uygun sürüm yoksa
              Mojang Java çalışma zamanı indirilir.
            </p>
          </Card>

          <Card className="p-6">
            <SectionTitle
              title="İndirme klasörü"
              hint="İndirilen modpack dosyaları bu klasörde saklanır."
              action={<IconFolder className="h-4 w-4 text-fg-25" />}
            />
            <Field label="Klasör yolu">
              <Input
                value={form.downloadDir}
                onChange={(event) => setForm({ ...form, downloadDir: event.target.value })}
              />
            </Field>
            <div className="mt-3">
              <Button size="sm" variant="ghost" onClick={resetDownloadDir} disabled={!health}>
                Varsayılana dön
              </Button>
            </div>
          </Card>
        </div>

        <div className="space-y-6">
          <Card className="p-6">
            <SectionTitle
              title="Tema"
              hint="Seçince uygulama hemen değişir ve kaydedilir."
            />
            <div className="grid grid-cols-2 gap-3">
              {THEMES.map((theme) => {
                const active = (form.theme || "minecraft") === theme.id;
                return (
                  <button
                    key={theme.id}
                    type="button"
                    onClick={async () => {
                      setError(null);
                      if (status === "error") setStatus("idle");
                      setForm({ ...form, theme: theme.id });
                      // Aninda uygulanir; Kaydet beklemeden kalici kaydedilir.
                      document.documentElement.dataset.theme = theme.id;
                      try { localStorage.setItem("fade-theme", theme.id); } catch { /* yoksay */ }
                      try {
                        // Kaydedilmis ayarlar uzerinden yalnizca tema yazilir;
                        // kaydedilmemis RAM/Java duzenlemeleri yanlislikla disari gitmez.
                        await api.settingsSave({ ...(settings ?? form), theme: theme.id });
                        await onReload();
                      } catch (err) {
                        setError(String(err));
                        setStatus("error");
                      }
                    }}
                    className={[
                      "flex items-center gap-3 rounded-xl border px-4 py-3 text-left transition",
                      active
                        ? "border-fade-400/40 bg-fade-500/10"
                        : "border-line-5 bg-bg-2 hover:border-line-15",
                    ].join(" ")}
                  >
                    <span
                      className={`h-8 w-8 shrink-0 rounded-lg bg-gradient-to-br ${theme.swatch} border border-line-10`}
                    />
                    <span>
                      <span className="block text-xs font-medium text-fg-strong">
                        {theme.label}
                      </span>
                      <span className="block text-[10px] text-fg-35">
                        {active ? "Etkin" : theme.hint}
                      </span>
                    </span>
                  </button>
                );
              })}
            </div>
          </Card>

          <Card className="p-6">
            <SectionTitle
              title="Konsol ve oyun"
              hint="Oyun kapandığında launcher davranışı."
            />
            <label className="flex items-start gap-2 text-xs text-fg-60">
              <input
                type="checkbox"
                className="mt-0.5"
                checked={form.showConsoleOnExit}
                onChange={(event) =>
                  setForm({ ...form, showConsoleOnExit: event.target.checked })
                }
              />
              <span>
                Oyun kapanınca konsolu göster
                <span className="mt-0.5 block text-[11px] text-fg-25">
                  Oyun hata ile kapanırsa konsol otomatik açılır.
                </span>
              </span>
            </label>

            <div className="mt-4">
              <label className="block text-xs text-fg-55" htmlFor="launch-behavior">
                Oyun açılınca launcher
              </label>
              <select
                id="launch-behavior"
                className="mt-1 w-full rounded-lg border border-line-5 bg-bg-2 px-3 py-2 text-xs text-fg-70"
                value={form.launchBehavior || "minimize"}
                onChange={(event) =>
                  setForm({ ...form, launchBehavior: event.target.value })
                }
              >
                <option value="minimize">Arka plana al (önerilen)</option>
                <option value="close">Kapat</option>
                <option value="keep">Açık bırak</option>
              </select>
              <p className="mt-1 text-[11px] text-fg-25">
                "Arka plana al" seçeneğinde oyun kapanınca launcher geri gelir.
              </p>
            </div>
          </Card>

          <Card className="p-6">
            <SectionTitle
              title="Microsoft girişi"
              hint="Kendi Azure uygulama kaydınızı kullanmak için istemci kimliği."
            />
            <Field
              label="Uygulama (istemci) kimliği"
              hint="Boş bırakılırsa launcher'ın yerleşik kimliği kullanılır. Azure portalında 'Mobil ve masaüstü uygulamaları' için genel istemci akışını açın."
            >
              <Input
                value={form.microsoftClientId}
                onChange={(event) =>
                  setForm({ ...form, microsoftClientId: event.target.value })
                }
                placeholder="00000000-0000-0000-0000-000000000000"
              />
            </Field>
            <p className="mt-3 text-[11px] leading-relaxed text-fg-30">
              Cihaz kodu akışı PKCE gerektirmez; kayıt sırasında yalnızca genel
              istemci izni verilmelidir.
            </p>
          </Card>


          <Card className="p-6">
            <SectionTitle title="Depolama" hint="Launcher verilerinin diskteki konumu." />
            <dl className="space-y-3 text-xs">
              <PathRow label="Veri klasörü" value={health?.paths.root} />
              <PathRow label="Veritabanı" value={health?.paths.database} />
              <PathRow label="Profiller" value={health?.paths.instances} />
              <PathRow label="İndirmeler" value={form.downloadDir} />
            </dl>
            <div className="mt-4 flex items-center gap-2">
              <Badge tone={health?.writable ? "ok" : "warn"}>
                {health?.writable ? "Yazılabilir" : "Kontrol edilemedi"}
              </Badge>
              {health && <Badge>Şema v{health.database.schemaVersion}</Badge>}
            </div>
            <div className="mt-4 flex flex-wrap gap-2">
              <Button size="sm" variant="ghost" onClick={exportSettings}>
                Ayarları dışa aktar
              </Button>
              <label className="inline-flex cursor-pointer items-center rounded-lg border border-line-5 bg-bg-2 px-3 py-1.5 text-xs text-fg-60 hover:border-line-15">
                Ayarları içe aktar
                <input
                  type="file"
                  accept="application/json"
                  className="hidden"
                  onChange={(event) => {
                    const file = event.target.files?.[0];
                    if (file) importSettings(file);
                    event.target.value = "";
                  }}
                />
              </label>
            </div>
          </Card>

          {status === "error" && (
            <div className="rounded-xl border border-danger-line bg-danger-bg px-4 py-3 text-xs text-danger">
              {error}
            </div>
          )}

          <Card className="p-4">
            <p className="text-[11px] leading-relaxed text-fg-35">
              Değişiklikler kaydedildiğinde profil oluşturma ekranındaki varsayılan
              RAM değerleri de güncellenir.
            </p>
          </Card>
        </div>
      </div>
    </PageShell>
  );
}

function PathRow({ label, value }: { label: string; value?: string }) {
  return (
    <div>
      <dt className="text-fg-30">{label}</dt>
      <dd
        className="mt-0.5 truncate font-mono text-[11px] text-fg-60"
        title={value}
      >
        {value ?? "—"}
      </dd>
    </div>
  );
}
