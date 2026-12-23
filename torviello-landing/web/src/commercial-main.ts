// Copyright (c) 2026 Torviello.
// Commercial entry: the licensing page (TD-05).
import { mount } from "svelte";

import "./bootstrap";
import CommercialPage from "./pages/CommercialPage.svelte";

const app = mount(CommercialPage, { target: document.getElementById("app") as HTMLElement });

export default app;
