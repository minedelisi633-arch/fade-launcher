import type { ReactNode } from "react";

type Tone = "default" | "accent" | "ok" | "warn";

const TONE: Record<Tone, string> = {
  default: "border-line-8 bg-bg-5 text-fg-55",
  accent: "border-fade-400/25 bg-fade-500/15 text-fade-400",
  ok: "border-cyan-glow/25 bg-cyan-glow/10 text-cyan-glow",
  warn: "border-warn-line bg-warn-bg text-warn",
};

export function Badge({
  children,
  tone = "default",
}: {
  children: ReactNode;
  tone?: Tone;
}) {
  return (
    <span
      className={[
        "inline-flex items-center rounded-md border px-2 py-0.5 text-[11px] font-medium",
        TONE[tone],
      ].join(" ")}
    >
      {children}
    </span>
  );
}
