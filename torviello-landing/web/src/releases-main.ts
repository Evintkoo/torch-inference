// Copyright (c) 2026 Torviello.
// Releases entry: every release with its notes (TD-08).
import { mount } from "svelte";

import "./bootstrap";
import "@torviello/design/src/typography/prose.css";
import ReleasesPage from "./pages/ReleasesPage.svelte";

const app = mount(ReleasesPage, { target: document.getElementById("app") as HTMLElement });

// The browser tried the hash before the page was in the document.
if (window.location.hash) document.getElementById(window.location.hash.slice(1))?.scrollIntoView();

export default app;
