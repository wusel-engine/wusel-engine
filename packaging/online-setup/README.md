# The online setup for Windows

`Wusel-Engine-Online-Setup.exe` is a small window that loads the newest full setup
(`Wusel-Engine-Setup.exe`), checks it against the `SHA256SUMS` of its release and starts it. It asks
nothing and installs nothing itself.

**The same file is in every release, byte for byte.** Windows (SmartScreen) and virus scanners know
programs by their fingerprint: a file that is new every day never gets a good name. So it is not
built with a release. It is built once by `.github/workflows/online-setup.yml` and kept under a tag
of its own, and every release gets a copy (`.github/scripts/online-setup.sh`). `kept.txt` says which:
the tag, and the SHA-256 of the file.

Whatever may change it learns from the release: the names of the two files above stay, everything
else is free. It is no part of the workspace (own `Cargo.lock`, no code of the engine).

**Changing it** costs the good name, so only for a mistake that matters:

1. Change it, and count up the version in `Cargo.toml` and the tag in `kept.txt`. The workflow tries
   it on Windows, with pictures, on every branch.
2. On `main` the workflow keeps the new file under the new tag and says its SHA-256.
3. Write that into `kept.txt`. From the next release on it is the new one; until then releases go out
   without it and say so.

The workflow builds it twice in different folders and compares. The same tools give the same file:
the version of Rust stands in the workflow, that of Microsoft's linker in the message of the tag.
