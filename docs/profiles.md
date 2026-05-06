# OrcaSlicer Profile Notes

OrcaSlicer stores user profiles as JSON under a per-OS directory:

| OS      | Path                                                  |
|---------|-------------------------------------------------------|
| Windows | `%APPDATA%\OrcaSlicer\user`                           |
| macOS   | `~/Library/Application Support/OrcaSlicer/user`       |
| Linux   | `~/.config/OrcaSlicer/user`                           |

Inside the user directory, profiles are organized by kind. The three kinds we sync:

- **printer** — machine definitions
- **filament** — material profiles
- **process** — print process / quality profiles

Each profile is a JSON document with stable identifying fields (`name`, `from`, `inherits`, etc.). OrcaSync computes a content hash over the canonicalized JSON to detect changes regardless of key ordering or whitespace.

> Schema details TBD — to be filled in as `orcasync-core` grows real parsing.
