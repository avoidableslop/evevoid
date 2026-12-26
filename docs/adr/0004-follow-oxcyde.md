# 0004: the look follows oxcyde, read only

evevoid reads `~/.config/xcywm/style.json` (else `shell.json`, plus `style.evevoid.json`) and never writes there: it is another program's configuration. Its own choices live in `~/.config/evevoid/look.json` with a `follow` flag. Switching follow off starts from the look that was being followed. When no oxcyde files exist, follow has nothing to follow and the Look page does not offer it.

Changes arrive through inotify on the two directories, on a blocking thread, so nothing runs while nothing changes. `XCYWM_STYLE` names another file for one run, as it does for oxcyde's programs. Own files are written to a temporary name and renamed, without following links.
