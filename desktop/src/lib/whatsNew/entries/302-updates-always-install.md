---
pr: 301
date: 2026-12-25
kind: fixed
title: Updates install even when Yap is slow to close
---
"Restart to update" no longer stops at "Failed to kill Yap. Please close it first then try again". The installer now waits a few seconds for Yap to close, and if something is still using it (an AI app's Yap connection, say), it moves the old version aside and installs anyway. The new Yap tidies the old one away when it starts.
