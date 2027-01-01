Torviello Serve
===============

Runs image models on your own computer and shows them on a web page.
This folder holds two programs that belong together. Keep them side by side.

    torviello-serve     start this one; it opens the page in your browser
    torviello-engine    the program that runs the models

Start
-----

macOS and Linux:   ./torviello-serve
Windows:           torviello-serve.exe

No model is in this download. The page offers some and downloads the one you
choose from Hugging Face, not from us. It is a converted copy of the maker's
model. After that, everything except downloading works
without a network.

If your computer refuses to start them
---------------------------------------

A release that is not signed, loaded with a web browser, is marked by the
system as coming from the internet. macOS then says that it cannot check the
program for malicious software and does not start it. Windows shows
"Windows protected your PC" instead of starting it.

A signed macOS download needs the internet the first time it starts, so that
macOS can ask Apple about it. After that it starts without a network.

The install command in the project's instructions fetches the download with
curl, which sets no such mark:
https://github.com/Evintkoo/torch-inference/blob/main/torviello-serve/README.md#install

Licences: LICENSE, NOTICE, COMMERCIAL_LICENSE.md and, for the work of others
that is built into the programs, THIRD_PARTY_LICENSES.txt.
