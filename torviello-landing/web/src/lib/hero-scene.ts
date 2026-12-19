// Copyright (c) 2026 Torviello.
// The hero as a real 3D scene: a road bending away into the distance with lanes
// of light flowing along it, a fence on one side and street lamps on the other,
// all modelled from the data in hero-road.ts. The light is the request path
// made visible: pulses travel from the camera toward the engine's horizon. The
// camera drifts and follows the pointer. Loaded on demand (dynamic import);
// the still photograph is the poster and the fallback.
import {
  AdditiveBlending,
  BoxGeometry,
  BufferGeometry,
  CanvasTexture,
  CatmullRomCurve3,
  Color,
  DynamicDrawUsage,
  Float32BufferAttribute,
  FogExp2,
  InstancedMesh,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  PerspectiveCamera,
  Points,
  PointsMaterial,
  Scene,
  ShaderMaterial,
  SRGBColorSpace,
  TubeGeometry,
  Vector3,
  WebGLRenderer,
} from "three";

import { poseFor } from "./hero-motion";
import { fencePosts, lamps, lanes, ROAD_WIDTH, roadPoints } from "./hero-road";

const FOG = 0x0b1020;
const ORANGE = new Color(0xff6a38);
const WARM = new Color(0xfff1e6);

const TRAIL_VERTEX = /* glsl */ `
  varying float vU;
  void main() {
    vU = uv.x;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  }
`;

// A faint, always-on streak plus a bright pulse that travels from the camera
// toward the horizon: one request, in light.
const TRAIL_FRAGMENT = /* glsl */ `
  uniform float time;
  uniform float speed;
  uniform float cycles;
  uniform float phase;
  uniform float strength;
  uniform vec3 tint;
  varying float vU;
  void main() {
    float f = fract(vU * cycles - time * speed + phase);
    float pulse = smoothstep(0.0, 0.03, f) * exp(-f * 9.0);
    float fade = smoothstep(0.0, 0.05, vU) * (1.0 - smoothstep(0.78, 1.0, vU));
    float a = (0.2 + 2.2 * pulse) * fade * strength;
    // The hottest part of a pulse burns white; the tail stays orange.
    vec3 colour = mix(tint, vec3(1.0, 0.94, 0.88), clamp((pulse - 0.35) * 1.6, 0.0, 1.0));
    gl_FragColor = vec4(colour * a, a);
  }
`;

export interface HeroScene {
  dispose(): void;
}

function glowTexture(): CanvasTexture {
  const size = 64;
  const canvas = document.createElement("canvas");
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext("2d")!;
  const g = ctx.createRadialGradient(size / 2, size / 2, 0, size / 2, size / 2, size / 2);
  g.addColorStop(0, "rgba(255,226,205,1)");
  g.addColorStop(0.25, "rgba(255,120,70,0.55)");
  g.addColorStop(1, "rgba(255,104,59,0)");
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, size, size);
  const texture = new CanvasTexture(canvas);
  texture.colorSpace = SRGBColorSpace;
  return texture;
}

/** Point on the road at `t` (0 near .. 1 far), moved sideways and up. */
function offsetPoint(curve: CatmullRomCurve3, t: number, lateral: number, height: number): Vector3 {
  const p = curve.getPointAt(t);
  const tangent = curve.getTangentAt(t);
  const side = new Vector3().crossVectors(new Vector3(0, 1, 0), tangent).normalize();
  return p.addScaledVector(side, lateral).setY(p.y + height);
}

function roadSurface(curve: CatmullRomCurve3, segments: number): BufferGeometry {
  const positions: number[] = [];
  const colors: number[] = [];
  const edge = new Color(0x131a30);
  const centre = new Color(0x0e1426);
  for (let i = 0; i <= segments; i += 1) {
    const t = i / segments;
    for (const side of [-1, 1] as const) {
      const p = offsetPoint(curve, t, (side * ROAD_WIDTH) / 2, 0);
      positions.push(p.x, p.y, p.z);
      const c = side === -1 ? edge : centre;
      colors.push(c.r, c.g, c.b);
    }
  }
  const index: number[] = [];
  for (let i = 0; i < segments; i += 1) {
    const a = i * 2;
    index.push(a, a + 1, a + 2, a + 1, a + 3, a + 2);
  }
  const geometry = new BufferGeometry();
  geometry.setAttribute("position", new Float32BufferAttribute(positions, 3));
  geometry.setAttribute("color", new Float32BufferAttribute(colors, 3));
  geometry.setIndex(index);
  return geometry;
}

export async function mountHeroScene(host: HTMLElement): Promise<HeroScene> {
  const renderer = new WebGLRenderer({ alpha: true, antialias: true, powerPreference: "low-power" });
  renderer.outputColorSpace = SRGBColorSpace;
  renderer.setClearColor(0x000000, 0);
  renderer.domElement.className = "tv-hero__canvas";
  host.appendChild(renderer.domElement);

  const scene = new Scene();
  scene.fog = new FogExp2(FOG, 0.024);
  const curve = new CatmullRomCurve3(
    roadPoints().map((p) => new Vector3(p.x, p.y, p.z)),
    false,
    "catmullrom",
    0.5,
  );
  const disposables: { dispose(): void }[] = [];
  const own = <T extends { dispose(): void }>(thing: T): T => {
    disposables.push(thing);
    return thing;
  };

  // The road.
  const surface = own(roadSurface(curve, 220));
  scene.add(new Mesh(surface, own(new MeshBasicMaterial({ vertexColors: true }))));

  // Lanes of light: a thin core and a wide, faint halo around each.
  const timeUniforms: { value: number }[] = [];
  for (const lane of lanes(34, 11)) {
    const path = new CatmullRomCurve3(
      Array.from({ length: 48 }, (_, i) => offsetPoint(curve, 0.01 + (i / 47) * 0.98, lane.lateral, lane.height)),
    );
    const tint = ORANGE.clone().lerp(WARM, lane.warmth);
    for (const [radius, strength] of [
      [lane.radius * 0.7, 1],
      [lane.radius * 3.4, 0.22],
    ] as const) {
      const geometry = own(new TubeGeometry(path, 220, radius, 5, false));
      const time = { value: 0 };
      timeUniforms.push(time);
      const material = own(
        new ShaderMaterial({
          uniforms: {
            time,
            speed: { value: lane.speed },
            cycles: { value: lane.cycles },
            phase: { value: lane.phase },
            strength: { value: strength },
            tint: { value: tint },
          },
          vertexShader: TRAIL_VERTEX,
          fragmentShader: TRAIL_FRAGMENT,
          transparent: true,
          depthWrite: false,
          blending: AdditiveBlending,
        }),
      );
      scene.add(new Mesh(geometry, material));
    }
  }

  // The fence on the right edge: posts and two rails.
  const posts = fencePosts(70, 5);
  const postGeometry = own(new BoxGeometry(0.05, 1, 0.05));
  const postMaterial = own(new MeshBasicMaterial({ color: 0x151c36 }));
  const fence = new InstancedMesh(postGeometry, postMaterial, posts.length);
  fence.instanceMatrix.setUsage(DynamicDrawUsage);
  posts.forEach((post, i) => {
    const base = offsetPoint(curve, post.along, post.lateral, 0);
    fence.setMatrixAt(i, new Matrix4().makeScale(1, post.height, 1).setPosition(base.x, post.height / 2, base.z));
  });
  scene.add(fence);
  for (const height of [0.22, 0.42]) {
    const rail = new CatmullRomCurve3(
      Array.from({ length: 40 }, (_, i) => offsetPoint(curve, 0.02 + (i / 39) * 0.96, ROAD_WIDTH / 2 + 0.55, height)),
    );
    const geometry = own(new TubeGeometry(rail, 160, 0.012, 4, false));
    scene.add(new Mesh(geometry, own(new MeshBasicMaterial({ color: 0x151c36 }))));
  }

  // Street lamps on the left: a pole and a soft glow.
  const glow = own(glowTexture());
  const lampPoints: number[] = [];
  const poles = lamps(11, 9);
  for (const lamp of poles) {
    const top = offsetPoint(curve, lamp.along, lamp.lateral, lamp.height);
    lampPoints.push(top.x, top.y, top.z);
    const base = offsetPoint(curve, lamp.along, lamp.lateral, 0);
    scene.add(new Mesh(own(new TubeGeometry(new CatmullRomCurve3([base, top]), 2, 0.016, 4, false)), own(new MeshBasicMaterial({ color: 0x151c36 }))));
  }
  const lampGeometry = own(new BufferGeometry());
  lampGeometry.setAttribute("position", new Float32BufferAttribute(lampPoints, 3));
  scene.add(
    new Points(
      lampGeometry,
      own(new PointsMaterial({ map: glow, size: 1.1, sizeAttenuation: true, transparent: true, depthWrite: false, blending: AdditiveBlending })),
    ),
  );

  const camera = new PerspectiveCamera(34, 1, 0.1, 140);
  const lookAt = curve.getPointAt(0.42).setY(-0.45);
  let pointerX = 0;
  let pointerY = 0;
  let frame = 0;
  let visible = true;
  let disposed = false;
  const started = performance.now();

  function resize(): void {
    const { clientWidth, clientHeight } = host;
    if (clientWidth === 0 || clientHeight === 0) return;
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    renderer.setSize(clientWidth, clientHeight, false);
    camera.aspect = clientWidth / clientHeight;
    camera.updateProjectionMatrix();
  }

  function draw(): void {
    frame = 0;
    if (disposed || !visible) return;
    const seconds = (performance.now() - started) / 1000;
    const pose = poseFor(pointerX, pointerY, seconds);
    for (const t of timeUniforms) t.value = seconds;
    // Low and close to the road, drifting a little, leaning with the pointer.
    camera.position.set(1.25 + pose.yaw * 1.1, 0.7 + pose.pitch * 0.9, 8.2);
    camera.lookAt(lookAt);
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
      for (const thing of disposables) thing.dispose();
      renderer.dispose();
      renderer.domElement.remove();
    },
  };
}
