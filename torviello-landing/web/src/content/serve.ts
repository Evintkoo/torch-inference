// Copyright (c) 2026 Torviello.
// TD-10: what the home page says about Torviello Serve once a release holds it.
// The commands are those of the install guide; a test keeps them equal.
import { links } from "./site";

const latest = `${links.repo}/releases/latest/download`;

const unix = (file: string, check: string): string =>
  `base=${latest}
curl -fLO $base/${file} && curl -fLO $base/checksums.txt \\
  && grep ' ${file}$' checksums.txt | ${check} -c - \\
  && tar -xzf ${file} -C "$HOME" && "$HOME/torviello-serve/torviello-serve"`;

const windows = `$base = "${latest}"
$zip = "torviello-serve-windows-x86_64.zip"
Remove-Item $zip, checksums.txt -ErrorAction SilentlyContinue
curl.exe -fLO "$base/$zip"; curl.exe -fLO "$base/checksums.txt"
$sum = $null
$sum = (Get-FileHash $zip -Algorithm SHA256).Hash
if ($sum -and (Select-String -Quiet -SimpleMatch "$($sum.ToLower())  $zip" checksums.txt)) {
  tar.exe -xf $zip -C $HOME
  if ($LASTEXITCODE -eq 0) { & "$HOME\\torviello-serve\\torviello-serve.exe" }
} else { "The download does not match its checksum." }`;

export const serveCopy = {
  action: { label: "Try it on your computer", href: "#try" },
  lines: ["Try it on your computer"],
  body: "Torviello Serve is one download with a web page. It finds objects in your photos and names what is in them. Your photos stay on your computer.",
  picture: "Torviello Serve after a photo was added: a box and a score for the bicycle, the person and the backpack in it.",
  caption: "Torviello Serve on the computer it runs on.",
  steps: [
    { title: "1. Start it", body: "Copy the command for your system into a terminal. It downloads Torviello Serve, checks the file and starts it. The page opens in your browser." },
    { title: "2. Get a model", body: "The page offers a small model of 15\u00a0MB, a converted copy of its maker's model. It comes from Hugging Face, not from us. Press Download once." },
    { title: "3. Add a photo", body: "Drop a photo on the page. The answer and the time it took appear beside it." },
  ],
  systems: [
    { id: "macos", label: "macOS", command: unix("torviello-serve-macos-arm64.tar.gz", "shasum -a 256") },
    { id: "linux", label: "Linux", command: unix("torviello-serve-linux-x86_64.tar.gz", "sha256sum") },
    { id: "windows", label: "Windows", command: windows },
  ],
  limits: "This version works with images only: no chat and no speech. It needs a Mac with Apple silicon, or Linux or Windows on x86-64. Linux and Windows will be tested by machine at each release; no person has tried them. The Windows and Linux programs are not signed, and the macOS ones only if the release's notes say so. Use the command: macOS and Windows can hold back a copy that a web browser downloads.",
  guide: { label: "Read the install guide", href: `${links.install}#torviello-serve` },
} as const;
