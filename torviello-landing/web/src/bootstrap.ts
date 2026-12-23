// Copyright (c) 2026 Torviello.
// Shared entry setup: local webfonts (Inter + JetBrains Mono per the token
// contract), the token stylesheets and the design-owned favicon. Each page
// entry (landing, benchmark report) imports this first, then mounts its page.
import "@torviello/design/src/typography/fonts";
import "@torviello/design/src/styles/tokens.css";
import "@torviello/design/src/styles/base.css";
import "@torviello/design/src/typography/type.css";
import faviconUrl from "@torviello/design/brand/favicon.svg?url";

// GOV-12.07: the favicon is owned by torviello-design and imported here.
const favicon = document.createElement("link");
favicon.rel = "icon";
favicon.type = "image/svg+xml";
favicon.href = faviconUrl;
document.head.appendChild(favicon);
