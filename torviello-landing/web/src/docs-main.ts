// Copyright (c) 2026 Torviello.
// Docs entry: every docs page ships its article as static markup and this
// mounts the shared chrome around it. The search index is a separate chunk,
// loaded the first time the search box is used.
import { mount } from "svelte";

import "./bootstrap";
import "@torviello/design/src/typography/prose.css";
import site from "virtual:docs-site";
import DocsPage from "./pages/DocsPage.svelte";

const app = mount(DocsPage, {
  target: document.getElementById("app") as HTMLElement,
  props: {
    site,
    current: document.body.dataset.docsPage ?? "index.html",
    loadSearch: async () => (await import("virtual:docs-search")).default,
  },
});

export default app;
