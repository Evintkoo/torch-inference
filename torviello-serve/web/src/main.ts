// Copyright (c) 2026 Torviello.
// The entry of the local app: the design unit's fonts, tokens and favicon, then
// the app. Everything is served by Serve itself; nothing comes from elsewhere.
import { mount } from "svelte";

import "@torviello/design/src/typography/fonts";
import "@torviello/design/src/styles/tokens.css";
import "@torviello/design/src/styles/base.css";
import "@torviello/design/src/typography/type.css";
import faviconUrl from "@torviello/design/brand/favicon.svg?url";
import sample from "@torviello/media/assets/landing/teams-trim.jpg?url";

import coco from "../../catalog/labels/coco-80.txt?url";
import imagenet from "../../catalog/labels/imagenet-1k.txt?url";
import App from "./App.svelte";

const favicon = document.createElement("link");
favicon.rel = "icon";
favicon.type = "image/svg+xml";
favicon.href = faviconUrl;
document.head.appendChild(favicon);

export default mount(App, { target: document.getElementById("app") as HTMLElement, props: { sample, labels: { imagenet, coco } } });
