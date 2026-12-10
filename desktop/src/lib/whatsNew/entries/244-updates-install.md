---
pr: 244
date: 2026-12-10
kind: fixed
title: Updates install even when Yap is opened mid-update
---
Opening Yap again while an update was installing could stop the installer with "Failed to kill Yap". Now a Yap opened mid-update steps aside and the installer opens the new version, and Yap closes its own helpers (such as an AI app's Yap tools) before installing.
