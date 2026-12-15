import type { ButtonHTMLAttributes, ReactNode } from "react";

type Variant = "primary" | "subtle" | "ghost" | "danger";
type Size = "sm" | "md" | "lg";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: Variant;
  size?: Size;
  icon?: ReactNode;
}

const VARIANT: Record<Variant, string> = {
  primary:
        "bg-gradient-to-r from-fade-500 to-fade-400 text-white shadow-[0_6px_20px_-8px_var(--color-fade-500)] hover:brightness-110",
  subtle:
    "bg-bg-6 text-fg-80 hover:bg-bg-10 hover:text-fg-strong border border-line-5",
  ghost: "text-fg-55 hover:bg-bg-5 hover:text-fg-strong",
  danger:
    "bg-danger-bg text-danger border border-danger-line hover:bg-danger-bg hover:text-danger",
};

const SIZE: Record<Size, string> = {
  sm: "h-8 px-3 text-xs gap-1.5",
  md: "h-10 px-4 text-sm gap-2",
  lg: "h-12 px-6 text-sm gap-2.5",
};

export function Button({
  variant = "subtle",
  size = "md",
  icon,
  className = "",
  children,
  ...rest
}: ButtonProps) {
  return (
    <button
      className={[
        "inline-flex select-none items-center justify-center rounded-lg font-medium transition",
        "disabled:cursor-not-allowed disabled:opacity-40",
        VARIANT[variant],
        SIZE[size],
        className,
      ].join(" ")}
      {...rest}
    >
      {icon}
      {children}
    </button>
  );
}
