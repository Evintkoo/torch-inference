// Copyright (c) 2026 Torviello.
// How the hero photograph is laid out as a 3D relief: the world size of the
// plane and how far the camera stands so the image covers the stage with a
// margin left for the pointer parallax. Pure, so it is tested without WebGL.

export interface Fit {
  /** Plane width and height in world units (height is always 2). */
  readonly width: number;
  readonly height: number;
  /** Visible world height at the plane, after the parallax margin. */
  readonly visibleHeight: number;
}

const PLANE_HEIGHT = 2;

/**
 * `imageAspect` and `stageAspect` are width over height; `margin` in 0..0.5 is
 * the share of the image kept outside the frame so the camera can move.
 */
export function coverFit(imageAspect: number, stageAspect: number, margin: number): Fit {
  if (!(imageAspect > 0) || !(stageAspect > 0)) throw new RangeError("aspect ratios must be positive");
  const keep = 1 - Math.min(Math.max(margin, 0), 0.5);
  const width = PLANE_HEIGHT * imageAspect;
  // A stage narrower than the image is filled by height; a wider one by width.
  const coverHeight = stageAspect < imageAspect ? PLANE_HEIGHT : width / stageAspect;
  return { width, height: PLANE_HEIGHT, visibleHeight: coverHeight * keep };
}

/** Camera distance at which `visibleHeight` fills a vertical field of view, in degrees. */
export function distanceFor(visibleHeight: number, fovDegrees: number): number {
  return visibleHeight / (2 * Math.tan((fovDegrees * Math.PI) / 360));
}
