import type { ReactNode } from "react";
import {
  IconHome,
  IconLayers,
  IconMegaphone,
  IconPuzzle,
  IconSettings,
  IconTerminal,
  IconUser,
} from "./icons";
import { SkinFace } from "./SkinFace";
import type { PageId } from "../App";
import type { AccountSummary } from "../types";

interface NavItem {
  id: PageId;
  label: string;
  icon: (props: { className?: string }) => ReactNode;
}

const NAV_ITEMS: NavItem[] = [
  { id: "home", label: "Ana Sayfa", icon: IconHome },
  { id: "profiles", label: "Profiller", icon: IconLayers },
  { id: "mods", label: "Modlar", icon: IconPuzzle },
  { id: "accounts", label: "Hesaplar", icon: IconUser },
  { id: "console", label: "Konsol", icon: IconTerminal },
  { id: "settings", label: "Ayarlar", icon: IconSettings },
];

const ADMIN_ITEM: NavItem = {
  id: "announcements",
  label: "Duyurular",
  icon: IconMegaphone,
};

export function Sidebar({
  page,
  onNavigate,
  version,
  activeAccount,
  isAdmin,
}: {
  page: PageId;
  onNavigate: (page: PageId) => void;
  version: string;
  activeAccount: AccountSummary | null;
  isAdmin: boolean;
}) {
  // Duyurular sayfasi yalnizca admin hesabi varken menude gorunur.
  const navItems = isAdmin
    ? [...NAV_ITEMS.slice(0, -1), ADMIN_ITEM, NAV_ITEMS[NAV_ITEMS.length - 1]]
    : NAV_ITEMS;
  return (
    <aside className="flex w-60 shrink-0 flex-col border-r border-line-5 bg-ink-950/70 px-3 py-5">
      <div className="flex items-center gap-3 px-2">
        <div className="grid h-9 w-9 place-items-center rounded-xl bg-gradient-to-br from-fade-500 to-cyan-glow text-base font-black text-white">
          F
        </div>
        <div className="leading-tight">
          <p className="text-[13px] font-semibold tracking-wide text-fg-strong">
            FADE
          </p>
          <p className="text-[10px] uppercase tracking-[0.2em] text-fg-30">
            Launcher
          </p>
        </div>
      </div>

      <nav className="mt-7 flex flex-col gap-0.5" aria-label="Ana menü">
        {navItems.map((item) => {
          const Icon = item.icon;
          const active = item.id === page;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onNavigate(item.id)}
              aria-current={active ? "page" : undefined}
              className={[
                "group flex items-center gap-2.5 rounded-lg px-3 py-2 text-[13px] transition",
                active
                  ? "bg-bg-7 text-fg-strong"
                  : "text-fg-45 hover:bg-bg-4 hover:text-fg-85",
              ].join(" ")}
            >
              <Icon
                className={`h-4 w-4 ${active ? "text-fade-400" : "text-fg-35 group-hover:text-fg-60"}`}
              />
              {item.label}
            </button>
          );
        })}
      </nav>

      <div className="mt-auto space-y-3">
        <button
          type="button"
          onClick={() => onNavigate("accounts")}
          title="Hesapları yönet"
          className="flex w-full items-center gap-2.5 rounded-xl border border-line-5 bg-bg-3 px-3 py-2.5 text-left transition hover:border-line-10 hover:bg-bg-5"
        >
          {activeAccount ? (
            <>
              <SkinFace
                skinUrl={activeAccount.skinUrl}
                uuid={activeAccount.uuid}
                kind={activeAccount.kind}
                name={activeAccount.name}
                size={32}
              />
              <div className="min-w-0 leading-tight">
                <p className="text-[10px] uppercase tracking-[0.16em] text-fg-25">
                  Etkin hesap
                </p>
                <p className="mt-0.5 truncate text-xs text-fg-70">
                  {activeAccount.name}
                </p>
              </div>
            </>
          ) : (
            <div className="leading-tight">
              <p className="text-[10px] uppercase tracking-[0.16em] text-fg-25">
                Etkin hesap
              </p>
              <p className="mt-1 text-xs text-fg-40">Hesap ekle</p>
            </div>
          )}
        </button>
        <p className="px-1 text-[10px] text-fg-20">v{version} beta · Windows</p>
      </div>
    </aside>
  );
}
