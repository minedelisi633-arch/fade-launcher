import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Badge } from "../components/ui/Badge";
import { Button } from "../components/ui/Button";
import { Card, SectionTitle } from "../components/ui/Card";
import { EmptyState } from "../components/ui/EmptyState";
import { Field, Input } from "../components/ui/Field";
import { Modal } from "../components/ui/Modal";
import {
  IconAlert,
  IconCheck,
  IconPlus,
  IconRefresh,
  IconTrash,
  IconUser,
} from "../components/icons";
import { PageShell } from "../components/PageShell";
import { SkinFace } from "../components/SkinFace";
import { api, isTauri } from "../lib/api";
import type { AccountSummary, MicrosoftCode, MicrosoftResult } from "../types";

type Tab = "microsoft" | "offline" | "elyby";

const KIND_LABEL: Record<string, string> = {
  microsoft: "Microsoft",
  offline: "Çevrimdışı",
  elyby: "Ely.by",
};

export function AccountsView({
  accounts,
  clientId,
  onReload,
}: {
  accounts: AccountSummary[];
  clientId: string;
  onReload: () => Promise<void>;
}) {
  const [editorOpen, setEditorOpen] = useState(false);
  const [tab, setTab] = useState<Tab>("microsoft");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [flow, setFlow] = useState<MicrosoftCode | null>(null);
  const [flowStatus, setFlowStatus] = useState<
    "idle" | "waiting" | "done" | "error" | "cancelled"
  >("idle");
  const [flowMessage, setFlowMessage] = useState<string | null>(null);

  const [offlineName, setOfflineName] = useState("");
  const [elyName, setElyName] = useState("");
  const [elyPassword, setElyPassword] = useState("");

  const [deleteTarget, setDeleteTarget] = useState<AccountSummary | null>(null);

  // Microsoft cihaz kodu akisinin sonucu backend'den olay ile gelir.
  useEffect(() => {
    if (!isTauri()) return;

    let disposed = false;
    let unlisten: (() => void) | undefined;

    listen<MicrosoftResult>("auth://microsoft", (event) => {
      const result = event.payload;
      setFlowStatus(result.status);
      setFlowMessage(result.message);
      setFlow((current) => (current?.flowId === result.flowId ? current : current));

      if (result.status === "done") {
        setNotice(`${result.account?.name ?? "Hesap"} eklendi`);
        onReload();
      }
      // Giris bitince uygulama ici pencere kapatilir.
      api.authCloseWindow().catch(() => undefined);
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
  }, [onReload]);

  async function startMicrosoft() {
    setBusy(true);
    setError(null);
    setFlowMessage(null);
    setFlowStatus("waiting");
    try {
      const code = await api.microsoftBegin(clientId.trim() || null);
      setFlow(code);
      // Giris sayfasi uygulama icinde acilir; kod onceden doldurulur.
      await api.authOpenWindow(code.verificationUriComplete).catch((err) => {
        setError(`Giriş penceresi açılamadı: ${err}`);
      });
    } catch (err) {
      setFlowStatus("error");
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function cancelMicrosoft() {
    if (!flow) return;
    try {
      await api.microsoftCancel(flow.flowId);
      setFlowStatus("cancelled");
      setFlowMessage("Giriş iptal edildi");
    } catch (err) {
      setError(String(err));
    }
  }

  async function addOffline() {
    setBusy(true);
    setError(null);
    try {
      const account = await api.addOfflineAccount(offlineName.trim());
      setNotice(`${account.name} eklendi`);
      setOfflineName("");
      setEditorOpen(false);
      await onReload();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function loginElyby() {
    setBusy(true);
    setError(null);
    try {
      const account = await api.elybyLogin(elyName.trim(), elyPassword);
      setNotice(`${account.name} eklendi`);
      setElyName("");
      setElyPassword("");
      setEditorOpen(false);
      await onReload();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function refresh(account: AccountSummary) {
    setBusy(true);
    setError(null);
    try {
      await api.refreshAccount(account.id);
      setNotice(`${account.name} yenilendi`);
      await onReload();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function selectAccount(account: AccountSummary) {
    setBusy(true);
    setError(null);
    try {
      await api.setDefaultAccount(account.id);
      setNotice(`${account.name} seçildi`);
      await onReload();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function confirmDelete() {
    if (!deleteTarget) return;
    setBusy(true);
    try {
      await api.deleteAccount(deleteTarget.id);
      setDeleteTarget(null);
      await onReload();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  function openEditor() {
    setEditorOpen(true);
    setTab("microsoft");
    setError(null);
    setFlow(null);
    setFlowStatus("idle");
    setFlowMessage(null);
  }

  function closeEditor() {
    if (flow && flowStatus === "waiting") {
      api.microsoftCancel(flow.flowId).catch(() => undefined);
    }
    setFlow(null);
    setFlowStatus("idle");
    setEditorOpen(false);
  }

  return (
    <PageShell
      title="Hesaplar"
      subtitle="Microsoft, çevrimdışı ve Ely.by hesaplarını yönetin. Tokenlar şifreli saklanır."
      actions={
        <Button variant="primary" icon={<IconPlus />} onClick={openEditor}>
          Hesap ekle
        </Button>
      }
    >
      {notice && (
        <p className="mb-4 flex items-center gap-2 rounded-lg border border-cyan-glow/20 bg-cyan-glow/5 px-3 py-2 text-xs text-cyan-glow">
          <IconCheck className="h-3.5 w-3.5" /> {notice}
        </p>
      )}
      {error && !editorOpen && (
        <p className="mb-4 rounded-lg border border-danger-line bg-danger-bg px-3 py-2 text-xs text-danger">
          {error}
        </p>
      )}

      <div className="grid flex-1 grid-cols-1 items-start gap-6 xl:grid-cols-[1.5fr_1fr]">
        <div className="space-y-4">
          {accounts.length === 0 ? (
            <Card className="p-6">
              <EmptyState
                icon={<IconUser className="h-8 w-8" />}
                title="Hesap yok"
                description="Microsoft, çevrimdışı veya Ely.by hesabı ekleyin. Eklediğiniz hesaplar arasında geçiş yapabilirsiniz."
                action={
                  <Button variant="subtle" onClick={openEditor}>
                    İlk hesabı ekle
                  </Button>
                }
              />
            </Card>
          ) : (
            accounts.map((account) => (
              <Card key={account.id} className="p-4">
                <div className="flex items-start gap-3">
                  <SkinFace
                    skinUrl={account.skinUrl}
                    uuid={account.uuid}
                    kind={account.kind}
                    name={account.name}
                    size={44}
                  />
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <p className="truncate text-sm font-medium text-fg-strong">
                        {account.name}
                      </p>
                      <Badge>{KIND_LABEL[account.kind] ?? account.kind}</Badge>
                      {account.isAdmin && <Badge tone="accent">Admin</Badge>}
                      {account.isDefault && <Badge tone="ok">Seçili hesap</Badge>}
                    </div>
                    <p className="mt-0.5 truncate font-mono text-[11px] text-fg-30">
                      {account.uuid}
                    </p>
                  </div>
                  <div className="flex shrink-0 items-center gap-0.5">
                    {account.kind !== "offline" && (
                      <Button
                        size="sm"
                        variant="ghost"
                        aria-label={`${account.name} hesabını yenile`}
                        disabled={busy}
                        onClick={() => refresh(account)}
                        icon={<IconRefresh className="h-3.5 w-3.5" />}
                      />
                    )}
                    <Button
                      size="sm"
                      variant="ghost"
                      aria-label={`${account.name} hesabını sil`}
                      onClick={() => {
                        setError(null);
                        setDeleteTarget(account);
                      }}
                      icon={<IconTrash className="h-3.5 w-3.5" />}
                    />
                  </div>
                </div>

                <div className="mt-3 flex items-center justify-between gap-2 border-t border-line-5 pt-3">
                  <Button
                    size="sm"
                    variant={account.isDefault ? "ghost" : "primary"}
                    disabled={account.isDefault || busy}
                    onClick={() => selectAccount(account)}
                  >
                    {account.isDefault ? "Seçili hesap" : "Hesabı seç"}
                  </Button>
                  <span className="text-[11px] text-fg-25">
                    {account.lastUsedAt
                      ? `Son kullanım: ${account.lastUsedAt}`
                      : "Henüz kullanılmadı"}
                  </span>
                </div>
              </Card>
            ))
          )}
        </div>

        <div className="space-y-4">
          <Card className="p-5">
            <SectionTitle title="Nasıl çalışır?" />
            <ul className="mt-3 space-y-3 text-[11px] leading-relaxed text-fg-40">
              <li>
                <span className="text-fg-70">Microsoft:</span> resmi OAuth 2.0
                cihaz kodu akışı. Xbox Live, XSTS, Minecraft Services ve oyun
                sahipliği kontrol edilir.
              </li>
              <li>
                <span className="text-fg-70">Çevrimdışı:</span> yerel UUID
                oluşturulur, sunucu doğrulaması yapılmaz.
              </li>
              <li>
                <span className="text-fg-70">Ely.by:</span> yggdrasil girişi
                yapılır; oyun authlib-injector ile başlatılır.
              </li>
            </ul>
          </Card>

          <Card className="flex items-start gap-3 p-4">
            <IconAlert className="mt-0.5 h-4 w-4 shrink-0 text-warn" />
            <p className="text-[11px] leading-relaxed text-fg-35">
              Tokenlar Windows DPAPI ile şifrelenir ve yalnızca Rust tarafında
              çözülür. Arayüze veya loglara hiçbir token yazılmaz. Microsoft
              istemci kimliği Ayarlar sayfasından değiştirilebilir.
            </p>
          </Card>
        </div>
      </div>

      <Modal
        open={editorOpen}
        title="Hesap ekle"
        description="Bir hesap türü seçin."
        onClose={closeEditor}
        width="max-w-xl"
      >
        <div className="mb-5 grid grid-cols-3 gap-2 rounded-xl bg-ink-900/70 p-1">
          {(["microsoft", "offline", "elyby"] as Tab[]).map((value) => (
            <button
              key={value}
              type="button"
              onClick={() => {
                setTab(value);
                setError(null);
              }}
              className={[
                "rounded-lg px-3 py-2 text-xs font-medium transition",
                tab === value
                  ? "bg-fade-500/15 text-fade-200"
                  : "text-fg-40 hover:text-fg-70",
              ].join(" ")}
            >
              {KIND_LABEL[value]}
            </button>
          ))}
        </div>

        {tab === "microsoft" && (
          <div className="space-y-4">
            <p className="text-xs leading-relaxed text-fg-45">
              Giriş sayfası uygulama içinde açılır ve kod otomatik doldurulur.
              Giriş bitince pencere kendiliğinden kapanır.
            </p>

            {flow && (
              <div className="rounded-xl border border-line-8 bg-ink-900/70 p-4 text-center">
                <p className="text-[11px] uppercase tracking-[0.18em] text-fg-30">
                  Kullanıcı kodu
                </p>
                <p className="mt-2 font-mono text-2xl font-bold tracking-[0.25em] text-fg-strong">
                  {flow.userCode}
                </p>
                <a
                  href={flow.verificationUriComplete}
                  target="_blank"
                  rel="noreferrer"
                  className="mt-2 inline-block text-xs text-fade-300 underline decoration-fade-500/40 underline-offset-4"
                >
                  {flow.verificationUri}
                </a>
                <p className="mt-2 text-[11px] text-fg-35">
                  {flowStatus === "waiting" && "Onay bekleniyor…"}
                  {flowStatus === "done" && "Giriş tamamlandı."}
                  {flowStatus === "error" && (flowMessage ?? "Giriş başarısız.")}
                  {flowStatus === "cancelled" && "Giriş iptal edildi."}
                </p>
                {flowStatus === "waiting" && (
                  <Button
                    size="sm"
                    variant="ghost"
                    className="mt-3"
                    onClick={cancelMicrosoft}
                  >
                    İptal et
                  </Button>
                )}
              </div>
            )}

            {error && <p className="text-xs text-danger">{error}</p>}

            <Button
              variant="primary"
              className="w-full"
              disabled={busy || flowStatus === "waiting"}
              onClick={startMicrosoft}
            >
              {flowStatus === "waiting"
                ? "Microsoft onayı bekleniyor…"
                : "Microsoft ile giriş yap"}
            </Button>
            <p className="text-[11px] leading-relaxed text-fg-25">
              İstemci kimliği:{" "}
              {clientId.trim() ? clientId.trim() : "yerleşik (varsayılan)"}. Microsoft
              sayfasındaki uygulama adı Azure kaydından gelir. "Fade Launcher"
              adını görmek için Ayarlar sayfasından kendi Azure istemci kimliğinizi
              girin.
            </p>
          </div>
        )}

        {tab === "offline" && (
          <div className="space-y-4">
            <Field
              label="Oyuncu adı"
              hint="3-16 karakter; harf, rakam ve alt çizgi. UUID bu addan üretilir."
            >
              <Input
                value={offlineName}
                onChange={(event) => setOfflineName(event.target.value)}
                placeholder="Steve"
                autoFocus
              />
            </Field>
            {error && <p className="text-xs text-danger">{error}</p>}
            <Button
              variant="primary"
              className="w-full"
              disabled={busy || offlineName.trim() === ""}
              onClick={addOffline}
            >
              {busy ? "Ekleniyor…" : "Çevrimdışı hesap ekle"}
            </Button>
          </div>
        )}

        {tab === "elyby" && (
          <div className="space-y-4">
            <Field
              label="Ely.by kullanıcı adı veya e-posta"
              hint="İki adımlı doğrulama açıksa şifreyi 'şifre:kod' olarak girin."
            >
              <Input
                value={elyName}
                onChange={(event) => setElyName(event.target.value)}
                placeholder="kullanici@ornek.com"
                autoComplete="username"
              />
            </Field>
            <Field label="Şifre">
              <Input
                type="password"
                value={elyPassword}
                onChange={(event) => setElyPassword(event.target.value)}
                placeholder="••••••••"
                autoComplete="current-password"
              />
            </Field>
            {error && <p className="text-xs text-danger">{error}</p>}
            <Button
              variant="primary"
              className="w-full"
              disabled={busy || elyName.trim() === "" || elyPassword === ""}
              onClick={loginElyby}
            >
              {busy ? "Giriş yapılıyor…" : "Ely.by ile giriş yap"}
            </Button>
            <p className="text-[11px] leading-relaxed text-fg-25">
              Şifre yalnızca giriş isteğinde kullanılır, kaydedilmez. Oyun
              başlatılırken authlib-injector jar'ı indirilip JVM
              argümanlarına eklenir.
            </p>
          </div>
        )}
      </Modal>

      <Modal
        open={deleteTarget !== null}
        title="Hesabı sil"
        description={
          deleteTarget ? `${deleteTarget.name} hesabı silinecek.` : undefined
        }
        onClose={() => setDeleteTarget(null)}
        footer={
          <>
            <Button variant="ghost" onClick={() => setDeleteTarget(null)}>
              Vazgeç
            </Button>
            <Button variant="danger" disabled={busy} onClick={confirmDelete}>
              Sil
            </Button>
          </>
        }
      >
        <p className="text-xs leading-relaxed text-fg-45">
          Hesap kaydı ve şifreli tokenlar silinir. Bu profil varsayılan hesabı
          kullanıyorsa başka bir hesap seçilmelidir.
        </p>
      </Modal>
    </PageShell>
  );
}
