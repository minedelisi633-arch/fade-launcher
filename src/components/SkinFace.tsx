import { useEffect, useRef, useState } from "react";
import { gradientFor, initials } from "../lib/format";

/**
 * Minecraft skininin yuzunu gosterir.
 *
 * - `skinUrl` varsa (Microsoft / Ely.by skin dokusu) yuz 8x8'den kesilip
 *   canvas'a cizilir. Canvas sadece gosterilir, okunmaz; boylece CORS gerekmez.
 * - Doku adresi yoksa mc-heads.net yuzu kullanilir.
 * - Ikisi de yoksa profil bas harfleri gosterilir.
 */
export function SkinFace({
  skinUrl,
  uuid,
  kind,
  name,
  size = 44,
  className = "rounded-xl",
}: {
  skinUrl?: string | null;
  uuid?: string | null;
  kind?: string | null;
  name: string;
  size?: number;
  className?: string;
}) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [drawn, setDrawn] = useState(false);
  const [imageFailed, setImageFailed] = useState(false);

  const texture = skinUrl ? skinUrl.replace(/^http:/i, "https:") : null;
  const headsUrl =
    !texture && uuid && kind && kind !== "offline"
      ? `https://mc-heads.net/avatar/${uuid}/${Math.min(128, Math.round(size * 2))}`
      : null;

  useEffect(() => {
    setDrawn(false);
    setImageFailed(false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [headsUrl]);

  useEffect(() => {
    setDrawn(false);
    setImageFailed(false);
    if (!texture) return;

    let cancelled = false;
    const image = new Image();

    image.onload = () => {
      const canvas = canvasRef.current;
      if (cancelled || !canvas) return;
      const context = canvas.getContext("2d");
      if (!context) return;

      context.imageSmoothingEnabled = false;
      context.clearRect(0, 0, 64, 64);
      context.drawImage(image, 8, 8, 8, 8, 0, 0, 64, 64);
      // Katman (sapka) varsa uzerine cizilir.
      context.drawImage(image, 40, 8, 8, 8, 0, 0, 64, 64);
      setDrawn(true);
    };

    image.onerror = () => {
      if (!cancelled) setImageFailed(true);
    };

    image.src = texture;

    return () => {
      cancelled = true;
    };
  }, [texture]);

  return (
    <div
      className={`relative grid shrink-0 place-items-center overflow-hidden bg-ink-800 ${drawn || imageFailed ? "" : `bg-gradient-to-br ${gradientFor(name)}`} ${className}`}
      style={{ width: size, height: size }}
    >
      {(texture || headsUrl) && (
        <canvas
          ref={canvasRef}
          width={64}
          height={64}
          className={drawn ? "absolute inset-0 h-full w-full object-cover" : "hidden"}
          style={{ imageRendering: "pixelated" }}
        />
      )}
      {headsUrl && !imageFailed && (
        <img
          src={headsUrl}
          alt=""
          className={`absolute inset-0 h-full w-full object-cover ${drawn ? "hidden" : ""}`}
          onError={() => setImageFailed(true)}
        />
      )}
      {!drawn && (!headsUrl || imageFailed) && (
        <span className="text-[13px] font-bold text-fg-strong">
          {initials(name)}
        </span>
      )}
    </div>
  );
}
