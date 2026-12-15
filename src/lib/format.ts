/** 1.2M biciminde sayi gosterir. */
export function formatCount(value: number): string {
  if (value >= 1_000_000) {
    return `${(value / 1_000_000).toFixed(1).replace(".0", "")}M`;
  }
  if (value >= 1_000) {
    return `${(value / 1_000).toFixed(1).replace(".0", "")}B`;
  }
  return String(value);
}

/** Bayt degerini MB/GB olarak gosterir. */
export function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }
  if (bytes >= 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }
  if (bytes >= 1024) {
    return `${(bytes / 1024).toFixed(0)} KB`;
  }
  return `${bytes} B`;
}

/** Saniyeyi "2 dk 15 sn" bicimine cevirir. */
export function formatDuration(seconds: number | null): string {
  if (seconds === null || !Number.isFinite(seconds) || seconds <= 0) {
    return "—";
  }
  const total = Math.round(seconds);
  if (total >= 3600) {
    const hours = Math.floor(total / 3600);
    const minutes = Math.round((total % 3600) / 60);
    return `${hours} sa ${minutes} dk`;
  }
  if (total >= 60) {
    const minutes = Math.floor(total / 60);
    const rest = total % 60;
    return `${minutes} dk ${rest} sn`;
  }
  return `${total} sn`;
}

/** Profil adindan 1-2 karakterlik kisa etiket uretir. */
export function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return "?";
  if (parts.length === 1) return parts[0].slice(0, 1).toUpperCase();
  return (parts[0][0] + parts[1][0]).toUpperCase();
}

/** Ayni profil her zaman ayni rengi alsin diye addan kucuk bir renk paleti secilir. */
// Her gradyan acik temada da okunan koyu tonlarla kuruludur; yazi her zaman beyaz kalir.
const GRADIENTS = [
  "from-fade-500 to-cyan-glow",
  "from-fade-500 to-fade-400",
  "from-fade-400 to-cyan-glow",
  "from-cyan-glow to-fade-500",
];

export function gradientFor(name: string): string {
  let hash = 0;
  for (let i = 0; i < name.length; i++) {
    hash = (hash * 31 + name.charCodeAt(i)) % 9973;
  }
  return GRADIENTS[hash % GRADIENTS.length];
}

export function loaderLabel(loader: string): string {
  switch (loader) {
    case "fabric":
      return "Fabric";
    case "quilt":
      return "Quilt";
    case "forge":
      return "Forge";
    case "neoforge":
      return "NeoForge";
    default:
      return "Vanilla";
  }
}

/** Kurulum calisiyor mu? */
export function isInstallActive(phase: string | undefined): boolean {
  return (
    phase === "preparing" ||
    phase === "checking" ||
    phase === "downloading" ||
    phase === "finalizing"
  );
}
