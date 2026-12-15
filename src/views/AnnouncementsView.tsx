import { useCallback, useEffect, useState } from "react";
import { Badge } from "../components/ui/Badge";
import { Button } from "../components/ui/Button";
import { Card, SectionTitle } from "../components/ui/Card";
import { EmptyState } from "../components/ui/EmptyState";
import { Field, Input, Textarea } from "../components/ui/Field";
import { Modal } from "../components/ui/Modal";
import {
  IconAlert,
  IconCheck,
  IconMegaphone,
  IconTrash,
} from "../components/icons";
import { PageShell } from "../components/PageShell";
import { api } from "../lib/api";
import type {
  Announcement,
  AnnouncementFeed,
  AnnouncementsStatus,
} from "../types";

function formatDate(value: string): string {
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

export function AnnouncementsView({
  feed,
  feedError,
  onReload,
}: {
  feed: AnnouncementFeed | null;
  feedError: string | null;
  onReload: () => Promise<void>;
}) {
  const [status, setStatus] = useState<AnnouncementsStatus | null>(null);
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const [url, setUrl] = useState("");
  const [anonKey, setAnonKey] = useState("");
  const [adminKey, setAdminKey] = useState("");

  const [deleteTarget, setDeleteTarget] = useState<Announcement | null>(null);

  const loadStatus = useCallback(async () => {
    try {
      const loaded = await api.announcementsStatus();
      setStatus(loaded);
      setUrl((current) => current || loaded.url);
    } catch (err) {
      setError(String(err));
    }
  }, []);

  useEffect(() => {
    loadStatus();
  }, [loadStatus]);

  async function publish() {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await api.createAnnouncement(title, body);
      setTitle("");
      setBody("");
      setNotice("Duyuru yayınlandı");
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
    setError(null);
    setNotice(null);
    try {
      await api.deleteAnnouncement(deleteTarget.id);
      setDeleteTarget(null);
      setNotice("Duyuru silindi");
      await onReload();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function saveService() {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await api.configureAnnouncements(
        url.trim(),
        anonKey.trim(),
        adminKey.trim() || null,
      );
      setAnonKey("");
      setAdminKey("");
      setNotice("Duyuru servisi ayarları kaydedildi");
      await loadStatus();
      await onReload();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  const configured = feed?.configured ?? status?.configured ?? false;
  const hasAdminKey = status?.hasAdminKey ?? false;
  const ready = configured && hasAdminKey;
  const announcements = feed?.announcements ?? [];

  return (
    <PageShell
      title="Duyurular"
      subtitle="Haber ve duyuruları yayınlayın. Yayınlanan duyurular herkesin Ana Sayfasında görünür."
      actions={<Badge tone="accent">Admin</Badge>}
    >
      {notice && (
        <p className="mb-4 flex items-center gap-2 rounded-lg border border-cyan-glow/20 bg-cyan-glow/5 px-3 py-2 text-xs text-cyan-glow">
          <IconCheck className="h-3.5 w-3.5" /> {notice}
        </p>
      )}
      {error && (
        <p className="mb-4 rounded-lg border border-danger-line bg-danger-bg px-3 py-2 text-xs text-danger">
          {error}
        </p>
      )}
      {feedError && !error && (
        <p className="mb-4 rounded-lg border border-warn-line bg-warn-bg px-3 py-2 text-xs text-warn">
          {feedError}
        </p>
      )}

      <div className="grid flex-1 grid-cols-1 items-start gap-6 xl:grid-cols-[1.5fr_1fr]">
        <div className="space-y-6">
          <Card className="p-6">
            <SectionTitle
              title="Yeni duyuru"
              hint="Başlık ve metin tüm launcher kullanıcılarına gösterilir."
            />
            <div className="space-y-4">
              <Field label="Başlık">
                <Input
                  value={title}
                  maxLength={120}
                  onChange={(event) => setTitle(event.target.value)}
                  placeholder="Örn. Yeni sürüm yayında"
                />
              </Field>
              <Field label="Duyuru metni">
                <Textarea
                  value={body}
                  maxLength={5000}
                  rows={6}
                  onChange={(event) => setBody(event.target.value)}
                  placeholder="Duyuru içeriğini yazın…"
                />
              </Field>
              {!ready && (
                <p className="text-[11px] leading-relaxed text-warn">
                  {!configured
                    ? "Önce sağdaki Duyuru servisi bölümünden Supabase adresi ve anon anahtarını kaydedin."
                    : "Yayınlamak için sağdaki bölümden service_role anahtarını kaydedin."}
                </p>
              )}
              <Button
                variant="primary"
                disabled={busy || !ready || !title.trim() || !body.trim()}
                onClick={publish}
              >
                {busy ? "Yayınlanıyor…" : "Duyuruyu yayınla"}
              </Button>
            </div>
          </Card>

          <Card className="p-6">
            <SectionTitle
              title="Yayınlanan duyurular"
              hint="En yeni duyuru üstte."
            />
            {announcements.length === 0 ? (
              <EmptyState
                icon={<IconMegaphone className="h-7 w-7" />}
                title="Henüz duyuru yok"
                description="Yayınladığınız duyurular burada listelenir."
              />
            ) : (
              <ul className="space-y-3">
                {announcements.map((announcement) => (
                  <li
                    key={announcement.id}
                    className="rounded-xl border border-line-5 bg-bg-2 p-4"
                  >
                    <div className="flex items-start justify-between gap-3">
                      <div className="min-w-0">
                        <p className="text-sm font-medium text-fg-strong">
                          {announcement.title}
                        </p>
                        <p className="mt-0.5 text-[11px] text-fg-30">
                          {formatDate(announcement.createdAt)}
                        </p>
                      </div>
                      <Button
                        size="sm"
                        variant="ghost"
                        aria-label={`${announcement.title} duyurusunu sil`}
                        disabled={busy}
                        onClick={() => {
                          setError(null);
                          setDeleteTarget(announcement);
                        }}
                        icon={<IconTrash className="h-3.5 w-3.5" />}
                      />
                    </div>
                    <p className="mt-2 whitespace-pre-line text-xs leading-relaxed text-fg-50">
                      {announcement.body}
                    </p>
                  </li>
                ))}
              </ul>
            )}
          </Card>
        </div>

        <div className="space-y-6">
          <Card className="p-6">
            <SectionTitle
              title="Duyuru servisi"
              hint="Supabase projesi ayarları."
              action={
                <Badge tone={configured ? "ok" : "warn"}>
                  {configured ? "Bağlı" : "Ayarlanmadı"}
                </Badge>
              }
            />
            <div className="space-y-4">
              <Field
                label="Supabase URL"
                hint="Örn. https://proje.supabase.co"
              >
                <Input
                  value={url}
                  onChange={(event) => setUrl(event.target.value)}
                  placeholder="https://proje.supabase.co"
                />
              </Field>
              <Field
                label="anon (public) anahtarı"
                hint={
                  status?.hasAnonKey
                    ? "Kayıtlı anahtar var. Değiştirmek için yeni anahtarı girin; boş bırakırsanız korunur."
                    : "Supabase projesinin public anon anahtarı."
                }
              >
                <Input
                  type="password"
                  value={anonKey}
                  onChange={(event) => setAnonKey(event.target.value)}
                  placeholder={status?.hasAnonKey ? "•••••••• (kayıtlı)" : ""}
                />
              </Field>
              <Field
                label="service_role anahtarı"
                hint={
                  status?.hasAdminKey
                    ? "Kayıtlı şifreli anahtar var. Değiştirmek için yeni anahtarı girin; boş bırakırsanız korunur."
                    : "Yalnızca admin cihazında şifreli saklanır, arayüze geri dönmez."
                }
              >
                <Input
                  type="password"
                  value={adminKey}
                  onChange={(event) => setAdminKey(event.target.value)}
                  placeholder={status?.hasAdminKey ? "•••••••• (kayıtlı)" : ""}
                />
              </Field>
              <Button
                variant="subtle"
                disabled={busy || !url.trim()}
                onClick={saveService}
              >
                {busy ? "Kaydediliyor…" : "Servis ayarlarını kaydet"}
              </Button>
            </div>
          </Card>

          <Card className="flex items-start gap-3 p-4">
            <IconAlert className="mt-0.5 h-4 w-4 shrink-0 text-warn" />
            <p className="text-[11px] leading-relaxed text-fg-35">
              Okuma herkese açık anon anahtarıyla yapılır. Yazma yalnızca
              Microsoft hesabı FadeMert olan admin hesabıyla ve service_role
              anahtarıyla yapılır. Anahtarlar loglara yazılmaz; service_role
              anahtarı Windows DPAPI ile şifrelenir.
            </p>
          </Card>
        </div>
      </div>

      <Modal
        open={deleteTarget !== null}
        title="Duyuruyu sil"
        description={
          deleteTarget ? `“${deleteTarget.title}” duyurusu silinecek.` : undefined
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
          Duyuru internetten ve tüm kullanıcıların Ana Sayfasından kaldırılır.
        </p>
      </Modal>
    </PageShell>
  );
}
