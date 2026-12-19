// Copyright (c) 2026 Torviello.
// The hero as a real 3D scene made from the hero photograph itself: the image
// is a finely subdivided plane whose vertices are pushed toward the camera by
// the blurred brightness of the picture, so each streak of light stands off
// the road, and the top of the frame recedes. The camera drifts and follows the
// pointer, which reveals the relief. Loaded on demand (dynamic import); the
// still photograph is the fallback and the poster until this is ready.
import {
  Mesh,
  PerspectiveCamera,
  PlaneGeometry,
  Scene,
  ShaderMaterial,
  SRGBColorSpace,
  type Texture,
  TextureLoader,
  Vector3,
  WebGLRenderer,
} from "three";

import { coverFit, distanceFor } from "./hero-fit";
import { poseFor } from "./hero-motion";

const FOV = 28;
const MARGIN = 0.2;
const SEGMENTS: readonly [number, number] = [360, 140];
/** Relief in world units: brightest light stands this far off the road, the top recedes by `RECEDE`. */
const RELIEF = 0.13;
const RECEDE = 0.3;

const VERTEX = /* glsl */ `
  uniform sampler2D map;
  uniform float relief;
  uniform float recede;
  varying vec2 vUv;
  varying float vLift;
  void main() {
    vUv = uv;
    // A heavily blurred read (mip level 5) so the relief follows whole streaks
    // of light as smooth ridges, never grain or fence texture.
    vec3 c = textureLod(map, uv, 5.0).rgb;
    float lum = dot(c, vec3(0.299, 0.587, 0.114));
    vLift = lum;
    vec3 p = position;
    p.z += lum * relief + (0.5 - uv.y) * recede;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(p, 1.0);
  }
`;

const FRAGMENT = /* glsl */ `
  uniform sampler2D map;
  varying vec2 vUv;
  varying float vLift;
  void main() {
    vec3 c = texture2D(map, vUv).rgb;
    // The light that stands off the road also glows a little; the rest of the
    // frame darkens toward the edges so the eye stays on the path.
    float vignette = smoothstep(1.05, 0.35, distance(vUv, vec2(0.5, 0.52)));
    c *= (0.9 + 0.3 * vLift) * mix(0.6, 1.0, vignette);
    gl_FragColor = vec4(c, 1.0);
    #include <colorspace_fragment>
  }
`;

export interface HeroScene {
  dispose(): void;
}

function load(url: string): Promise<Texture> {
  return new Promise((resolve, reject) => {
    new TextureLoader().load(url, resolve, undefined, reject);
  });
}

export async function mountHeroScene(host: HTMLElement, imageUrl: string): Promise<HeroScene> {
  const texture = await load(imageUrl);
  texture.colorSpace = SRGBColorSpace;
  const image = texture.image as { width: number; height: number };
  const imageAspect = image.width / image.height;

  const renderer = new WebGLRenderer({ antialias: true, powerPreference: "low-power" });
  renderer.outputColorSpace = SRGBColorSpace;
  renderer.domElement.className = "tv-hero__canvas";
  host.appendChild(renderer.domElement);

  const scene = new Scene();
  const fit = coverFit(imageAspect, host.clientWidth / Math.max(host.clientHeight, 1) || imageAspect, MARGIN);
  const material = new ShaderMaterial({
    uniforms: { map: { value: texture }, relief: { value: RELIEF }, recede: { value: RECEDE } },
    vertexShader: VERTEX,
    fragmentShader: FRAGMENT,
  });
  const geometry = new PlaneGeometry(fit.width, fit.height, SEGMENTS[0], SEGMENTS[1]);
  scene.add(new Mesh(geometry, material));

  const camera = new PerspectiveCamera(FOV, 1, 0.1, 50);
  const centre = new Vector3(0, 0, 0);

  let pointerX = 0;
  let pointerY = 0;
  let frame = 0;
  let visible = true;
  let disposed = false;
  let distance = 4;
  const started = performance.now();

  function resize(): void {
    const { clientWidth, clientHeight } = host;
    if (clientWidth === 0 || clientHeight === 0) return;
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    renderer.setSize(clientWidth, clientHeight, false);
    camera.aspect = clientWidth / clientHeight;
    distance = distanceFor(coverFit(imageAspect, camera.aspect, MARGIN).visibleHeight, FOV);
    camera.updateProjectionMatrix();
  }

  function draw(): void {
    frame = 0;
    if (disposed || !visible) return;
    const pose = poseFor(pointerX, pointerY, (performance.now() - started) / 1000);
    // Orbit a little around the centre of the frame: the relief reveals itself.
    camera.position.set(Math.sin(pose.yaw) * distance * 0.22, -Math.sin(pose.pitch) * distance * 0.16, distance);
    camera.lookAt(centre);
    renderer.render(scene, camera);
    frame = requestAnimationFrame(draw);
  }

  const onPointer = (event: PointerEvent): void => {
    const box = host.getBoundingClientRect();
    pointerX = ((event.clientX - box.left) / box.width) * 2 - 1;
    pointerY = ((event.clientY - box.top) / box.height) * 2 - 1;
  };
  const resizeObserver = new ResizeObserver(resize);
  resizeObserver.observe(host);
  const visibility = new IntersectionObserver((entries) => {
    visible = entries.some((entry) => entry.isIntersecting);
    if (visible && frame === 0) frame = requestAnimationFrame(draw);
  });
  visibility.observe(host);
  window.addEventListener("pointermove", onPointer, { passive: true });
  resize();
  frame = requestAnimationFrame(draw);

  return {
    dispose(): void {
      disposed = true;
      cancelAnimationFrame(frame);
      window.removeEventListener("pointermove", onPointer);
      resizeObserver.disconnect();
      visibility.disconnect();
      geometry.dispose();
      material.dispose();
      texture.dispose();
      renderer.dispose();
      renderer.domElement.remove();
    },
  };
}
