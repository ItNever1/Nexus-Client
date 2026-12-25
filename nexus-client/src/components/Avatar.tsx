import { useState } from "react";

/**
 * Голова скина Minecraft без внешних API: берём официальную текстуру
 * (textures.minecraft.net) и вырезаем область головы 8×8 пикселей.
 */
export function Avatar({
  skinUrl,
  name,
  size = 44,
}: {
  skinUrl: string | null;
  name: string;
  size?: number;
}) {
  const [failed, setFailed] = useState(false);
  const showSkin = Boolean(skinUrl) && !failed;
  const initials = name
    .split(/\s+/)
    .map((p) => p[0])
    .join("")
    .slice(0, 2)
    .toUpperCase();

  return (
    <div
      className="relative shrink-0 overflow-hidden rounded-xl border border-white/12 shadow-inner"
      style={{ width: size, height: size }}
      title={name}
    >
      {showSkin ? (
        <img
          src={skinUrl ?? ""}
          alt={name}
          onError={() => setFailed(true)}
          className="h-full w-full object-cover"
          style={{
            imageRendering: "pixelated",
            // голова скина: 8×8 в левом верхнем углу 64×64
            objectPosition: "-100% -100%",
            transform: "scale(1)",
            width: "100%",
            height: "100%",
            clipPath: "inset(0)",
          }}
        />
      ) : (
        <div
          className="flex h-full w-full items-center justify-center text-[13px] font-bold text-white/90"
          style={{
            background: "linear-gradient(135deg, #8B5CF6, #38BDF8)",
          }}
        >
          {initials || "?"}
        </div>
      )}
    </div>
  );
}
