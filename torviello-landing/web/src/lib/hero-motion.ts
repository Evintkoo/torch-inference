// Copyright (c) 2026 Torviello.
// Whether the hero may run its 3D mark, and the camera pose for a pointer
// position. Pure functions: the WebGL scene lives in hero-scene.ts and is
// loaded only when this says yes.

export interface HeroCapabilities {
  /** The visitor asked the system for less motion. */
  readonly reducedMotion: boolean;
  /** A WebGL context can be created. */
  readonly webgl: boolean;
  /** The visitor asked the browser to save data: keep the photograph only. */
  readonly saveData: boolean;
}

export function shouldRenderMark(capabilities: HeroCapabilities): boolean {
  return capabilities.webgl && !capabilities.reducedMotion && !capabilities.saveData;
}

export interface Pose {
  readonly yaw: number;
  readonly pitch: number;
}

const MAX_YAW = 0.5;
const MAX_PITCH = 0.28;
const SWAY = 0.22;

/** Pointer position in -1..1 on both axes, plus elapsed seconds, to a pose. */
export function poseFor(pointerX: number, pointerY: number, seconds: number): Pose {
  const clamp = (value: number) => Math.max(-1, Math.min(1, value));
  return {
    yaw: clamp(pointerX) * MAX_YAW + Math.sin(seconds * 0.6) * SWAY,
    pitch: clamp(pointerY) * MAX_PITCH + Math.cos(seconds * 0.45) * SWAY * 0.4,
  };
}
