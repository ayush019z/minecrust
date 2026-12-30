import React, { useEffect, useRef } from "react";
import * as skinview3d from "skinview3d";

interface SkinViewerProps {
  uuid?: string | null;
  username?: string;
  customSkinUrl?: string | null;
  width?: number;
  height?: number;
  className?: string;
}

/** Generates a crisp classic Steve skin data URL so the 3D viewer works 100% offline. */
function makeClassicSteveSkin(): string {
  const c = document.createElement("canvas");
  c.width = 64;
  c.height = 64;
  const ctx = c.getContext("2d")!;

  const fill = (x: number, y: number, w: number, h: number, color: string) => {
    ctx.fillStyle = color;
    ctx.fillRect(x, y, w, h);
  };

  // Head base (skin)
  fill(0, 0, 32, 16, "#b58563");
  // Hair top & sides
  fill(8, 0, 8, 8, "#4a3321");
  fill(0, 8, 8, 4, "#4a3321");
  fill(8, 8, 8, 2, "#4a3321");
  fill(16, 8, 16, 4, "#4a3321");
  fill(24, 8, 8, 8, "#4a3321");
  // Eyes
  fill(9, 12, 2, 1, "#f4f4f4");
  fill(10, 12, 1, 1, "#4c549c");
  fill(13, 12, 2, 1, "#f4f4f4");
  fill(13, 12, 1, 1, "#4c549c");
  // Nose & mouth
  fill(11, 13, 2, 1, "#8c5c43");
  fill(10, 14, 4, 1, "#6b412c");

  // Torso (teal shirt)
  fill(16, 16, 24, 16, "#1f8f9b");
  fill(20, 20, 8, 2, "#197580");
  // Arms
  fill(40, 16, 16, 8, "#1f8f9b");
  fill(40, 24, 16, 8, "#b58563");
  fill(32, 48, 16, 8, "#1f8f9b");
  fill(32, 56, 16, 8, "#b58563");

  // Legs (indigo jeans + dark boots)
  fill(0, 16, 16, 14, "#3b4785");
  fill(0, 30, 16, 2, "#4f4f54");
  fill(16, 48, 16, 14, "#3b4785");
  fill(16, 62, 16, 2, "#4f4f54");

  return c.toDataURL("image/png");
}

export const SkinViewer: React.FC<SkinViewerProps> = ({
  uuid,
  customSkinUrl,
  width = 220,
  height = 280,
  className = "",
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const viewer = new skinview3d.SkinViewer({
      canvas,
      width,
      height,
      alpha: true,
    });

    viewer.autoRotate = true;
    viewer.autoRotateSpeed = 0.45;
    viewer.zoom = 0.85;
    viewer.animation = new skinview3d.WalkingAnimation();
    viewer.animation.speed = 0.65;

    const fallback = makeClassicSteveSkin();
    if (customSkinUrl) {
      viewer.loadSkin(customSkinUrl).catch(() => viewer.loadSkin(fallback));
    } else if (uuid) {
      const clean = uuid.replace(/-/g, "");
      viewer
        .loadSkin(`https://crafatar.com/skins/${clean}?overlay`)
        .catch(() => viewer.loadSkin(fallback));
    } else {
      viewer.loadSkin(fallback);
    }

    return () => {
      viewer.dispose();
    };
  }, [uuid, customSkinUrl, width, height]);

  return (
    <canvas
      ref={canvasRef}
      width={width}
      height={height}
      className={`cursor-grab active:cursor-grabbing ${className}`}
    />
  );
};
