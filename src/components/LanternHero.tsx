import React, { useRef, useState } from "react";
import { motion } from "framer-motion";
import { Flame, Play, Square } from "lucide-react";
import { TiltCard } from "./TiltCard";

interface LanternHeroProps {
  name: string;
  loader: string;
  versionId: string;
  notes?: string;
  ramMb: number;
  accent: string;
  badgeBg: string;
  isLatest: boolean;
  isRunning: boolean;
  isBusy: boolean;
  blockIcon: React.ReactNode;
  onPlay: () => void;
}

const EMBERS = [
  { x: 64, y: 24, size: 5, dur: 5.2, delay: 0 },
  { x: 72, y: 66, size: 4, dur: 6.4, delay: 0.9 },
  { x: 80, y: 34, size: 6, dur: 7.1, delay: 1.7 },
  { x: 88, y: 72, size: 4, dur: 5.8, delay: 0.4 },
  { x: 93, y: 26, size: 5, dur: 6.8, delay: 2.1 },
  { x: 68, y: 48, size: 3, dur: 4.9, delay: 1.3 },
];

export const LanternHero: React.FC<LanternHeroProps> = ({
  name,
  loader,
  versionId,
  notes,
  ramMb,
  accent,
  badgeBg,
  isLatest,
  isRunning,
  isBusy,
  blockIcon,
  onPlay,
}) => {
  const ref = useRef<HTMLElement>(null);
  const [lightsOn, setLightsOn] = useState(false);
  const [pos, setPos] = useState({ x: 74, y: 48 });

  const handleMove = (e: React.MouseEvent<HTMLElement>) => {
    const el = ref.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const x = ((e.clientX - rect.left) / rect.width) * 100;
    const y = ((e.clientY - rect.top) / rect.height) * 100;
    setPos({ x, y });
  };

  return (
    <motion.section
      ref={ref}
      onMouseMove={handleMove}
      onMouseLeave={() => setPos({ x: 74, y: 48 })}
      initial={{ opacity: 0, scale: 0.985 }}
      animate={{ opacity: 1, scale: 1 }}
      transition={{ duration: 0.28, ease: [0.22, 1, 0.36, 1] }}
      className="relative flex min-h-[168px] shrink-0 items-center justify-between overflow-hidden rounded-2xl border border-white/[0.1] bg-[#0a0c0a] px-7 py-6"
    >
      {/* Subtle voxel grid revealed softly by lantern light */}
      <div
        className="pointer-events-none absolute inset-0 opacity-[0.07]"
        style={{
          backgroundImage:
            "linear-gradient(to right, rgba(255,255,255,0.4) 1px, transparent 1px), linear-gradient(to bottom, rgba(255,255,255,0.4) 1px, transparent 1px)",
          backgroundSize: "24px 24px",
        }}
      />

      {/* Right-side glowing Minecraft night cabin silhouette */}
      <div className="pointer-events-none absolute right-40 top-1/2 -translate-y-1/2 opacity-85 max-md:hidden">
        <div className="relative h-[96px] w-[112px]">
          {/* Roof */}
          <div
            className="mx-auto h-0 w-0"
            style={{
              borderLeft: "56px solid transparent",
              borderRight: "56px solid transparent",
              borderBottom: "32px solid #1b1f1a",
            }}
          />
          {/* Cabin body */}
          <div className="relative mx-auto flex h-[60px] w-[86px] flex-col items-center justify-end border border-white/[0.06] bg-[#161915] pb-0">
            {/* Warm glowing lantern window */}
            <motion.div
              animate={{ opacity: [0.85, 1, 0.88] }}
              transition={{ duration: 2.8, repeat: Infinity, ease: "easeInOut" }}
              className="absolute top-3 left-3 h-4 w-4 rounded-[2px] bg-[#f5b44c]"
              style={{
                boxShadow: "0 0 18px 6px rgba(245, 180, 76, 0.35)",
              }}
            />
            <div className="absolute top-3 right-3 h-4 w-4 rounded-[2px] bg-[#f5b44c]/70" />
            {/* Door */}
            <div className="h-6 w-4 rounded-t-[2px] border border-white/[0.08] bg-[#241c14]" />
          </div>
          {/* Soft warm ground bounce */}
          <div
            className="mx-auto mt-0.5 h-2 w-[104px] rounded-full blur-[5px]"
            style={{ backgroundColor: "rgba(245, 180, 76, 0.28)" }}
          />
        </div>
      </div>

      {/* Warm drifting torch embers */}
      <div className="pointer-events-none absolute inset-0 overflow-hidden">
        {EMBERS.map((e, i) => (
          <motion.span
            key={i}
            style={{
              left: `${e.x}%`,
              top: `${e.y}%`,
              width: e.size,
              height: e.size,
              backgroundColor: i % 2 === 0 ? "#f5b44c" : accent,
            }}
            initial={{ opacity: 0.16, y: 0 }}
            animate={{ opacity: [0.14, 0.55, 0.14], y: [0, -14, 0] }}
            transition={{
              duration: e.dur,
              delay: e.delay,
              repeat: Infinity,
              ease: "easeInOut",
            }}
            className="absolute rounded-[1px]"
          />
        ))}
      </div>

      {/* Cursor-following Lantern / Torchlight layer */}
      <div
        className="pointer-events-none absolute inset-0 transition-opacity duration-300"
        style={{
          opacity: lightsOn ? 0.25 : 1,
          background: `radial-gradient(340px circle at ${pos.x}% ${pos.y}%, rgba(245, 180, 76, 0.20), rgba(10, 12, 10, 0.10) 42%, rgba(8, 10, 8, 0.62) 78%)`,
        }}
      />

      {/* Full biome ambient tint when lights are toggled on */}
      <div
        className="pointer-events-none absolute inset-0 transition-opacity duration-300"
        style={{
          opacity: lightsOn ? 1 : 0,
          background: `linear-gradient(125deg, rgba(245, 180, 76, 0.12) 0%, transparent 45%, ${badgeBg} 100%)`,
        }}
      />

      {/* Lantern Lights Toggle */}
      <button
        type="button"
        onClick={() => setLightsOn((v) => !v)}
        className="absolute right-4 top-3.5 z-20 flex items-center gap-1.5 rounded-full border border-white/[0.12] bg-[#131613]/85 px-2.5 py-1 text-[11px] text-[#d6dbd2] backdrop-blur-sm transition-colors hover:border-[#f5b44c]/50 hover:text-[#f5b44c]"
      >
        <Flame className={`h-3 w-3 ${lightsOn ? "text-[#f5b44c]" : "text-[#a8b0a4]"}`} />
        {lightsOn ? "Lights off" : "Lights on"}
      </button>

      {/* Left-aligned content (always bright & legible) */}
      <div className="relative z-10 flex items-center gap-5">
        <TiltCard maxTilt={10}>{blockIcon}</TiltCard>
        <div>
          <div className="flex items-center gap-2">
            <span
              style={{ color: accent, backgroundColor: badgeBg }}
              className="rounded-md px-2 py-0.5 text-[11px] font-medium"
            >
              {loader}
            </span>
            <span className="tabular text-[12px] text-[#c2c8be]">Minecraft {versionId}</span>
            {isLatest && (
              <span className="rounded-md border border-[#46c959]/40 bg-[#46c959]/12 px-2 py-0.5 text-[10px] font-medium text-[#46c959]">
                Latest
              </span>
            )}
          </div>
          <h1 className="mt-1 text-[28px] font-semibold tracking-tight text-[#f5f7f3]">
            {name}
          </h1>
          <p className="mt-0.5 text-[12px] text-[#a8b0a4]">
            {notes || `${ramMb} MB allocated`}
          </p>
        </div>
      </div>

      {/* Right-aligned primary Play action */}
      <div className="relative z-10 mt-5 self-end sm:mt-0 sm:self-center">
        <motion.button
          whileHover={{ y: -1, scale: 1.03 }}
          whileTap={{ scale: 0.96 }}
          onClick={onPlay}
          disabled={isBusy}
          className="mc-play-btn flex h-11 items-center gap-2 rounded-xl bg-[#46c959] px-6 text-[14px] font-semibold text-[#0b170d] transition-colors hover:bg-[#56d969] disabled:opacity-50"
        >
          {isRunning ? (
            <>
              <Square className="h-4 w-4 fill-current" />
              Running
            </>
          ) : (
            <>
              <Play className="h-4 w-4 fill-current" />
              {isBusy ? "Preparing" : "Play"}
            </>
          )}
        </motion.button>
      </div>
    </motion.section>
  );
};
