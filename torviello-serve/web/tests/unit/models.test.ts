// Copyright (c) 2026 Torviello.
import { expect, test } from "bun:test";

import { actionsFor, firstOffer, isBusy, onDisk, preparation } from "../../src/models";
import { detector, model } from "../server";

test("T-WEB-4: each state allows only what is possible in it", () => {
  expect(Object.fromEntries((["absent", "downloading", "ready", "loading", "loaded", "failed"] as const)
    .map((state) => [state, actionsFor(model({ state }))]))).toEqual({
    absent: ["download"],
    downloading: ["cancel"],
    ready: ["load", "delete"],
    loading: [],
    loaded: ["try", "unload"],
    failed: ["retry"],
  });
});

test("the first start offers the recommended classifier only while no model is on disk", () => {
  const list = [detector(), model({ id: "big", recommended: false }), model()];
  expect(firstOffer(list)?.id).toBe("mobilenet");
  expect(firstOffer([model({ state: "downloading" })])?.id).toBe("mobilenet");
  expect(firstOffer([model({ state: "failed" })])?.id).toBe("mobilenet");
  for (const state of ["ready", "loading", "loaded"] as const) {
    expect(firstOffer([...list, detector({ state })])).toBeNull();
  }
  expect(firstOffer([detector()])).toBeNull();
});

test("on disk means it can be loaded or is loaded", () => {
  expect(onDisk([model({ state: "absent" }), model({ state: "ready" }), model({ state: "failed" }), model({ state: "loaded" })]).map((m) => m.state))
    .toEqual(["ready", "loaded"]);
});

test("only a download or a load is worth asking about every second", () => {
  expect(isBusy([model({ state: "loaded" })])).toBe(false);
  expect(isBusy([model({ state: "downloading" })])).toBe(true);
  expect(isBusy([model({ state: "loading" })])).toBe(true);
});

test("the presets say how each family's pictures are prepared", () => {
  expect(preparation("imagenet", 224)).toEqual({
    resize_shorter: 256, resize_filter: "bicubic", image_mean: [0.485, 0.456, 0.406], image_std: [0.229, 0.224, 0.225], detector_output: null,
  });
  expect(preparation("detr", 640)).toEqual({ resize_shorter: 0, resize_filter: "triangle", image_mean: [], image_std: [], detector_output: "detr" });
  expect(preparation("none", 640)).toEqual({ resize_shorter: 0, resize_filter: "triangle", image_mean: [], image_std: [], detector_output: null });
});
