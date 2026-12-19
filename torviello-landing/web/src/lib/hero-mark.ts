// Copyright (c) 2026 Torviello.
// The hero's 3D brand mark: the approved logo outlines, extruded and lit, with
// a slow sway and a pointer-led tilt. Loaded on demand (dynamic import) so the
// page ships no three.js until the visitor can use it; the photograph stays as
// the fallback and the backdrop.
import {
  AmbientLight,
  Box3,
  Color,
  DirectionalLight,
  ExtrudeGeometry,
  Group,
  Mesh,
  MeshStandardMaterial,
  PerspectiveCamera,
  PointLight,
  Scene,
  SRGBColorSpace,
  Vector3,
  WebGLRenderer,
} from "three";
import { SVGLoader } from "three/examples/jsm/loaders/SVGLoader.js";

import markSvg from "@torviello/design/brand/logo-mark.svg?raw";

import { poseFor } from "./hero-motion";

// The SVG paints the bar and leg with gradients, which the loader does not
// resolve: use the gradients' mid tones. Order follows the file: bar, leg, tip.
const FILLS = ["#F96D41", "#F8663B", "#EDEAE6"] as const;
const DEPTH = [5, 5, 6.5] as const;

export interface HeroMark {
  dispose(): void;
}

function buildMark(): Group {
  const data = new SVGLoader().parse(markSvg);
  const group = new Group();
  data.paths.forEach((path, index) => {
    // The orange parts are satin; the pale tip is matte so the orange rim light
    // does not stain it pink.
    const material = new MeshStandardMaterial({
      color: new Color(FILLS[index] ?? FILLS[0]),
      metalness: index === 2 ? 0.05 : 0.3,
      roughness: index === 2 ? 0.55 : 0.4,
    });
    for (const shape of path.toShapes()) {
      const geometry = new ExtrudeGeometry(shape, {
        depth: DEPTH[index] ?? 5,
        bevelEnabled: true,
        bevelThickness: 0.6,
        bevelSize: 0.5,
        bevelSegments: 3,
        curveSegments: 14,
      });
      const mesh = new Mesh(geometry, material);
      // The tip sits proud of the leg it overlays.
      mesh.position.z = index === 2 ? 1.2 : 0;
      group.add(mesh);
    }
  });
  // SVG space is y-down: flip, then centre the group on the origin.
  group.scale.y = -1;
  const box = new Box3().setFromObject(group);
  const centre = box.getCenter(new Vector3());
  group.children.forEach((child) => child.position.sub(new Vector3(centre.x, -centre.y, centre.z)));
  return group;
}

export function mountHeroMark(host: HTMLElement): HeroMark {
  const renderer = new WebGLRenderer({ alpha: true, antialias: true, powerPreference: "low-power" });
  renderer.outputColorSpace = SRGBColorSpace;
  renderer.setClearColor(0x000000, 0);
  renderer.domElement.className = "tv-hero__canvas";
  host.appendChild(renderer.domElement);

  const scene = new Scene();
  const mark = buildMark();
  scene.add(mark);
  scene.add(new AmbientLight(0xffffff, 0.9));
  const key = new DirectionalLight(0xffe2d2, 2.4);
  key.position.set(-30, 40, 60);
  scene.add(key);
  const glow = new PointLight(0xff683b, 1800, 220);
  glow.position.set(34, -14, 26);
  scene.add(glow);

  const camera = new PerspectiveCamera(32, 1, 1, 400);
  camera.position.set(0, 0, 74);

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
    // Keep the whole mark in frame on a short, wide stage.
    camera.position.z = camera.aspect < 2.4 ? 130 : 74;
    camera.updateProjectionMatrix();
  }

  function draw(): void {
    frame = 0;
    if (disposed || !visible) return;
    const pose = poseFor(pointerX, pointerY, (performance.now() - started) / 1000);
    mark.rotation.y = pose.yaw;
    mark.rotation.x = pose.pitch;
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
      mark.traverse((node) => {
        if (node instanceof Mesh) {
          node.geometry.dispose();
          (node.material as MeshStandardMaterial).dispose();
        }
      });
      renderer.dispose();
      renderer.domElement.remove();
    },
  };
}
